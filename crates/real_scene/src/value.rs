//! Component data as a tree that tools can show and change without knowing the
//! component's type.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::{self, Display};

use serde::de::{self, DeserializeOwned, IntoDeserializer, Visitor};
use serde::ser::{self, Serialize};

/// The choices of each enum type that was met, by type name.
pub type Choices = BTreeMap<&'static str, &'static [&'static str]>;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Stands for "whatever is usual here". Use it for a new list item, an
    /// option that was switched on, or the data of another enum choice.
    Default,
    Unit,
    Bool(bool),
    Integer(i128),
    Number(f64),
    Text(String),
    None,
    Some(Box<Value>),
    List(Vec<Value>),
    /// The name is empty for plain tuples.
    Tuple(&'static str, Vec<Value>),
    Struct(&'static str, Vec<(&'static str, Value)>),
    Map(Vec<(Value, Value)>),
    Enum {
        name: &'static str,
        choice: &'static str,
        data: Box<Value>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Problem(String);

impl Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Problem {}
impl ser::Error for Problem {
    fn custom<T: Display>(message: T) -> Self {
        Self(message.to_string())
    }
}
impl de::Error for Problem {
    fn custom<T: Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

type Result<T> = std::result::Result<T, Problem>;

impl Value {
    /// The value and the choices of the enums in it.
    pub fn describe<T: Serialize + DeserializeOwned>(data: &T) -> Result<(Self, Choices)> {
        let value = data.serialize(Writer)?;
        let choices = RefCell::default();
        T::deserialize(Reader {
            value: &value,
            omit: true,
            choices: &choices,
        })?;
        Ok((value, choices.into_inner()))
    }

    pub fn build<T: DeserializeOwned>(&self) -> Result<T> {
        let choices = RefCell::default();
        let read = |omit| {
            T::deserialize(Reader {
                value: self,
                omit,
                choices: &choices,
            })
        };
        // Leaving fields out uses the type's own defaults, where it has any.
        read(true).or_else(|_| read(false))
    }
}

// ----------------------------------------------------------------- data to tree

struct Writer;

struct Items {
    items: Vec<Value>,
    finish: Finish,
}

enum Finish {
    List,
    Tuple(&'static str),
    Choice(&'static str, &'static str),
}

struct Fields {
    name: &'static str,
    choice: Option<&'static str>,
    fields: Vec<(&'static str, Value)>,
}

#[derive(Default)]
struct Pairs {
    key: Option<Value>,
    pairs: Vec<(Value, Value)>,
}

fn items(length: Option<usize>, finish: Finish) -> Result<Items> {
    Ok(Items {
        items: Vec::with_capacity(length.unwrap_or(0)),
        finish,
    })
}

impl Items {
    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        self.items.push(value.serialize(Writer)?);
        Ok(())
    }

    fn finish(self) -> Result<Value> {
        Ok(match self.finish {
            Finish::List => Value::List(self.items),
            Finish::Tuple(name) => Value::Tuple(name, self.items),
            Finish::Choice(name, choice) => Value::Enum {
                name,
                choice,
                data: Box::new(Value::Tuple("", self.items)),
            },
        })
    }
}

macro_rules! write_items {
    ($($trait:ident $method:ident),*) => {$(
        impl ser::$trait for Items {
            type Ok = Value;
            type Error = Problem;
            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
                self.push(value)
            }
            fn end(self) -> Result<Value> {
                self.finish()
            }
        }
    )*};
}
write_items!(
    SerializeSeq serialize_element,
    SerializeTuple serialize_element,
    SerializeTupleStruct serialize_field,
    SerializeTupleVariant serialize_field
);

macro_rules! write_fields {
    ($($trait:ident),*) => {$(
        impl ser::$trait for Fields {
            type Ok = Value;
            type Error = Problem;
            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                key: &'static str,
                value: &T,
            ) -> Result<()> {
                self.fields.push((key, value.serialize(Writer)?));
                Ok(())
            }
            fn end(self) -> Result<Value> {
                Ok(match self.choice {
                    None => Value::Struct(self.name, self.fields),
                    Some(choice) => Value::Enum {
                        name: self.name,
                        choice,
                        data: Box::new(Value::Struct(choice, self.fields)),
                    },
                })
            }
        }
    )*};
}
write_fields!(SerializeStruct, SerializeStructVariant);

impl ser::SerializeMap for Pairs {
    type Ok = Value;
    type Error = Problem;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<()> {
        self.key = Some(key.serialize(Writer)?);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        let key = self.key.take().unwrap_or(Value::Unit);
        self.pairs.push((key, value.serialize(Writer)?));
        Ok(())
    }
    fn end(self) -> Result<Value> {
        Ok(Value::Map(self.pairs))
    }
}

macro_rules! write_plain {
    ($($method:ident $type:ty => $kind:ident $as:ty),*) => {$(
        fn $method(self, value: $type) -> Result<Value> {
            Ok(Value::$kind(value as $as))
        }
    )*};
}

impl ser::Serializer for Writer {
    type Ok = Value;
    type Error = Problem;
    type SerializeSeq = Items;
    type SerializeTuple = Items;
    type SerializeTupleStruct = Items;
    type SerializeTupleVariant = Items;
    type SerializeMap = Pairs;
    type SerializeStruct = Fields;
    type SerializeStructVariant = Fields;

    write_plain!(
        serialize_bool bool => Bool bool,
        serialize_i8 i8 => Integer i128, serialize_i16 i16 => Integer i128,
        serialize_i32 i32 => Integer i128, serialize_i64 i64 => Integer i128,
        serialize_u8 u8 => Integer i128, serialize_u16 u16 => Integer i128,
        serialize_u32 u32 => Integer i128, serialize_u64 u64 => Integer i128,
        serialize_f32 f32 => Number f64, serialize_f64 f64 => Number f64
    );
    fn serialize_char(self, value: char) -> Result<Value> {
        Ok(Value::Text(value.into()))
    }
    fn serialize_str(self, value: &str) -> Result<Value> {
        Ok(Value::Text(value.into()))
    }
    fn serialize_bytes(self, value: &[u8]) -> Result<Value> {
        let bytes = value.iter().map(|&byte| Value::Integer(byte.into()));
        Ok(Value::List(bytes.collect()))
    }
    fn serialize_none(self) -> Result<Value> {
        Ok(Value::None)
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Value> {
        Ok(Value::Some(Box::new(value.serialize(Writer)?)))
    }
    fn serialize_unit(self) -> Result<Value> {
        Ok(Value::Unit)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<Value> {
        Ok(Value::Unit)
    }
    fn serialize_unit_variant(
        self,
        name: &'static str,
        _: u32,
        choice: &'static str,
    ) -> Result<Value> {
        Ok(Value::Enum {
            name,
            choice,
            data: Box::new(Value::Unit),
        })
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<Value> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        _: u32,
        choice: &'static str,
        value: &T,
    ) -> Result<Value> {
        Ok(Value::Enum {
            name,
            choice,
            data: Box::new(value.serialize(self)?),
        })
    }
    fn serialize_seq(self, length: Option<usize>) -> Result<Items> {
        items(length, Finish::List)
    }
    fn serialize_tuple(self, length: usize) -> Result<Items> {
        items(Some(length), Finish::Tuple(""))
    }
    fn serialize_tuple_struct(self, name: &'static str, length: usize) -> Result<Items> {
        items(Some(length), Finish::Tuple(name))
    }
    fn serialize_tuple_variant(
        self,
        name: &'static str,
        _: u32,
        choice: &'static str,
        length: usize,
    ) -> Result<Items> {
        items(Some(length), Finish::Choice(name, choice))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Pairs> {
        Ok(Pairs::default())
    }
    fn serialize_struct(self, name: &'static str, length: usize) -> Result<Fields> {
        Ok(Fields {
            name,
            choice: None,
            fields: Vec::with_capacity(length),
        })
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        _: u32,
        choice: &'static str,
        length: usize,
    ) -> Result<Fields> {
        Ok(Fields {
            name,
            choice: Some(choice),
            fields: Vec::with_capacity(length),
        })
    }
}

// ----------------------------------------------------------------- tree to data

#[derive(Clone, Copy)]
struct Reader<'a> {
    value: &'a Value,
    /// Leave out the fields of [`Value::Default`] structs instead of filling
    /// each one in.
    omit: bool,
    choices: &'a RefCell<Choices>,
}

const DEFAULT: &Value = &Value::Default;

impl<'a> Reader<'a> {
    fn with(self, value: &'a Value) -> Self {
        Self { value, ..self }
    }

    fn unexpected<T>(self, wanted: &str) -> Result<T> {
        Err(Problem(format!(
            "expected {wanted}, found {:?}",
            self.value
        )))
    }

    fn seq<'de, V: Visitor<'de>>(self, values: &'a [Value], visitor: V) -> Result<V::Value> {
        visitor.visit_seq(List {
            reader: self,
            values: values.iter(),
        })
    }

    fn fixed<'de, V: Visitor<'de>>(self, length: usize, visitor: V) -> Result<V::Value> {
        match self.value {
            Value::Tuple(_, values) | Value::List(values) => self.seq(values, visitor),
            Value::Default => self.seq(&vec![Value::Default; length], visitor),
            _ => self.unexpected("several values"),
        }
    }

    fn fields<'de, V: Visitor<'de>>(
        self,
        names: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        let fields: Vec<(&str, &Value)> = match self.value {
            Value::Struct(_, fields) => fields.iter().map(|(name, value)| (*name, value)).collect(),
            Value::Default if self.omit => Vec::new(),
            Value::Default => names.iter().map(|name| (*name, DEFAULT)).collect(),
            _ => return self.unexpected("fields"),
        };
        visitor.visit_map(Named {
            reader: self,
            fields: fields.into_iter(),
            next: DEFAULT,
        })
    }
}

struct List<'a> {
    reader: Reader<'a>,
    values: std::slice::Iter<'a, Value>,
}

impl<'de> de::SeqAccess<'de> for List<'_> {
    type Error = Problem;
    fn next_element_seed<T: de::DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>> {
        let Some(value) = self.values.next() else {
            return Ok(None);
        };
        seed.deserialize(self.reader.with(value)).map(Some)
    }
    fn size_hint(&self) -> Option<usize> {
        Some(self.values.len())
    }
}

struct Named<'a> {
    reader: Reader<'a>,
    fields: std::vec::IntoIter<(&'a str, &'a Value)>,
    next: &'a Value,
}

impl<'de> de::MapAccess<'de> for Named<'_> {
    type Error = Problem;
    fn next_key_seed<K: de::DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>> {
        let Some((name, value)) = self.fields.next() else {
            return Ok(None);
        };
        self.next = value;
        seed.deserialize(name.into_deserializer()).map(Some)
    }
    fn next_value_seed<V: de::DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value> {
        seed.deserialize(self.reader.with(self.next))
    }
}

struct Entries<'a> {
    reader: Reader<'a>,
    pairs: std::slice::Iter<'a, (Value, Value)>,
    next: &'a Value,
}

impl<'de> de::MapAccess<'de> for Entries<'_> {
    type Error = Problem;
    fn next_key_seed<K: de::DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>> {
        let Some((key, value)) = self.pairs.next() else {
            return Ok(None);
        };
        self.next = value;
        seed.deserialize(self.reader.with(key)).map(Some)
    }
    fn next_value_seed<V: de::DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value> {
        seed.deserialize(self.reader.with(self.next))
    }
}

struct Choice<'a> {
    choice: &'a str,
    data: Reader<'a>,
}

impl<'de, 'a> de::EnumAccess<'de> for Choice<'a> {
    type Error = Problem;
    type Variant = Reader<'a>;
    fn variant_seed<V: de::DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Reader<'a>)> {
        Ok((
            seed.deserialize(self.choice.into_deserializer())?,
            self.data,
        ))
    }
}

impl<'de> de::VariantAccess<'de> for Reader<'_> {
    type Error = Problem;
    fn unit_variant(self) -> Result<()> {
        Ok(())
    }
    fn newtype_variant_seed<T: de::DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value> {
        seed.deserialize(self)
    }
    fn tuple_variant<V: Visitor<'de>>(self, length: usize, visitor: V) -> Result<V::Value> {
        self.fixed(length, visitor)
    }
    fn struct_variant<V: Visitor<'de>>(
        self,
        names: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        self.fields(names, visitor)
    }
}

macro_rules! read_numbers {
    ($($method:ident $visit:ident $type:ty),*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
            match self.value {
                // Saturates, so a slider can never produce an invalid file.
                Value::Integer(value) => {
                    visitor.$visit((*value).clamp(<$type>::MIN as i128, <$type>::MAX as i128) as $type)
                }
                Value::Number(value) => visitor.$visit(*value as $type),
                Value::Default => visitor.$visit(1 as $type),
                _ => self.unexpected("a number"),
            }
        }
    )*};
}

impl<'de> de::Deserializer<'de> for Reader<'_> {
    type Error = Problem;

    read_numbers!(
        deserialize_i8 visit_i8 i8, deserialize_i16 visit_i16 i16,
        deserialize_i32 visit_i32 i32, deserialize_i64 visit_i64 i64,
        deserialize_u8 visit_u8 u8, deserialize_u16 visit_u16 u16,
        deserialize_u32 visit_u32 u32, deserialize_u64 visit_u64 u64
    );

    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_f64(visitor)
    }
    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match self.value {
            Value::Number(value) => visitor.visit_f64(*value),
            Value::Integer(value) => visitor.visit_f64(*value as f64),
            Value::Default => visitor.visit_f64(1.0),
            _ => self.unexpected("a number"),
        }
    }
    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match self.value {
            Value::Bool(value) => visitor.visit_bool(*value),
            Value::Default => visitor.visit_bool(false),
            _ => self.unexpected("yes or no"),
        }
    }
    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match self.value {
            Value::Default => visitor.visit_char(' '),
            _ => self.deserialize_str(visitor),
        }
    }
    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match self.value {
            Value::Text(value) => visitor.visit_str(value),
            Value::Default => visitor.visit_str(""),
            _ => self.unexpected("text"),
        }
    }
    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_str(visitor)
    }
    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_seq(visitor)
    }
    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_seq(visitor)
    }
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match self.value {
            Value::None | Value::Default => visitor.visit_none(),
            Value::Some(value) => visitor.visit_some(self.with(value)),
            _ => visitor.visit_some(self),
        }
    }
    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_unit()
    }
    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value> {
        visitor.visit_unit()
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value> {
        visitor.visit_newtype_struct(self)
    }
    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.fixed(0, visitor)
    }
    fn deserialize_tuple<V: Visitor<'de>>(self, length: usize, visitor: V) -> Result<V::Value> {
        self.fixed(length, visitor)
    }
    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        length: usize,
        visitor: V,
    ) -> Result<V::Value> {
        self.fixed(length, visitor)
    }
    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        let pairs = match self.value {
            Value::Map(pairs) => pairs.as_slice(),
            Value::Default => &[],
            Value::Struct(..) => return self.fields(&[], visitor),
            _ => return self.unexpected("a map"),
        };
        visitor.visit_map(Entries {
            reader: self,
            pairs: pairs.iter(),
            next: DEFAULT,
        })
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        names: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        self.fields(names, visitor)
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        choices: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        self.choices.borrow_mut().insert(name, choices);
        let (choice, data) = match self.value {
            Value::Enum { choice, data, .. } => (*choice, &**data),
            Value::Default => match choices.first() {
                Some(first) => (*first, DEFAULT),
                None => return self.unexpected("a choice"),
            },
            _ => return self.unexpected("a choice"),
        };
        visitor.visit_enum(Choice {
            choice,
            data: self.with(data),
        })
    }
    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_str(visitor)
    }
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match self.value {
            Value::Default | Value::Unit => visitor.visit_unit(),
            Value::Bool(_) => self.deserialize_bool(visitor),
            Value::Integer(_) => self.deserialize_i64(visitor),
            Value::Number(_) => self.deserialize_f64(visitor),
            Value::Text(_) => self.deserialize_str(visitor),
            Value::None | Value::Some(_) => self.deserialize_option(visitor),
            Value::List(_) | Value::Tuple(..) => self.deserialize_seq(visitor),
            Value::Struct(..) | Value::Map(_) => self.deserialize_map(visitor),
            Value::Enum { .. } => self.unexpected("a plain value"),
        }
    }
    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_unit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    enum Kind {
        Plain,
        Round {
            #[serde(default = "seven")]
            radius: f32,
        },
        Pair(u8, Option<String>),
    }
    fn seven() -> f32 {
        7.0
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Thing {
        kind: Kind,
        sizes: Vec<(f32, bool)>,
        limit: Option<f32>,
    }

    #[test]
    fn values_survive_and_defaults_are_filled_in() {
        let thing = Thing {
            kind: Kind::Pair(3, Some("x".into())),
            sizes: vec![(0.1, true)],
            limit: None,
        };
        let (value, choices) = Value::describe(&thing).unwrap();
        assert_eq!(value.build::<Thing>().unwrap(), thing);
        assert_eq!(choices["Kind"], ["Plain", "Round", "Pair"]);

        let Value::Struct(_, mut fields) = value else {
            panic!("not a struct")
        };
        fields[0].1 = Value::Enum {
            name: "Kind",
            choice: "Round",
            data: Box::new(Value::Default),
        };
        fields[1].1 = Value::List(vec![Value::Default]);
        fields[2].1 = Value::Some(Box::new(Value::Default));
        assert_eq!(
            Value::Struct("Thing", fields).build::<Thing>().unwrap(),
            Thing {
                kind: Kind::Round { radius: 7.0 },
                sizes: vec![(1.0, false)],
                limit: Some(1.0),
            }
        );
    }
}
