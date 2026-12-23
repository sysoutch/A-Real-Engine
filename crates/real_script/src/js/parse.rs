//! Makes a script ready to run: takes out the types of TypeScript, and turns
//! `import` and `export` into calls that work the same way in every browser and
//! on computers. Lines stay where they were, so that errors name the right one.
//!
//! This reads the whole language, but only as far as needed to know what is a
//! type and what is a value. Nothing is checked beyond that.

use std::collections::HashSet;

use super::lex::{self, problem, Kind, Problem, Token};

type Done = Result<(), Problem>;

/// A part of the text and what comes in its place.
struct Edit {
    start: usize,
    end: usize,
    new: String,
}

/// Something that other files can import.
struct Export {
    name: String,
    /// What to write to read its value.
    value: String,
}

struct Parser<'a> {
    text: &'a str,
    typescript: bool,
    token: Token,
    /// Where the token before ended.
    before: usize,
    edits: Vec<Edit>,
    /// Brackets that turned out not to belong to an arrow function.
    not_arrows: HashSet<usize>,
    in_async: bool,
    in_generator: bool,
    /// `in` ends an expression, in the head of a `for`.
    no_in: bool,
    /// Between `?` and `:`, where `(a): b => c` could be read in two ways.
    in_choice: bool,
    /// After `extends`, where a `?` belongs to that and not to an `infer`.
    in_extends: bool,
    exports: Vec<Export>,
    /// Imports that are passed on at once.
    passed_on: Vec<String>,
    /// Names made with `let` or `var` outside of functions.
    changeable: HashSet<String>,
    imports: usize,
}

struct Mark {
    token: Token,
    before: usize,
    edits: usize,
}

const TS_ONLY: &str = "is only possible in TypeScript, in a file that ends in .ts";

/// Returns the finished code. Problems come with their line, starting at 1.
pub(super) fn prepare(text: &str, typescript: bool) -> Result<String, (usize, String)> {
    let line = |problem: Problem| {
        let before = &text.as_bytes()[..problem.at.min(text.len())];
        let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
        (line, problem.text)
    };
    let nothing = Token {
        kind: Kind::End,
        start: 0,
        end: 0,
        newline: false,
    };
    let mut parser = Parser {
        text,
        typescript,
        token: nothing,
        before: 0,
        edits: Vec::new(),
        not_arrows: HashSet::new(),
        in_async: false,
        in_generator: false,
        no_in: false,
        in_choice: false,
        in_extends: false,
        exports: Vec::new(),
        passed_on: Vec::new(),
        changeable: HashSet::new(),
        imports: 0,
    };
    parser.file().map_err(line)?;
    Ok(parser.finish())
}

/// Words that no expression starts with.
const RESERVED: [&str; 24] = [
    "break",
    "case",
    "catch",
    "const",
    "continue",
    "debugger",
    "default",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "finally",
    "for",
    "if",
    "in",
    "instanceof",
    "return",
    "switch",
    "throw",
    "try",
    "var",
    "while",
    "with",
];

const OPERATORS: [&str; 25] = [
    "||",
    "&&",
    "??",
    "|",
    "^",
    "&",
    "==",
    "!=",
    "===",
    "!==",
    "<",
    ">",
    "<=",
    ">=",
    "<<",
    ">>",
    ">>>",
    "+",
    "-",
    "*",
    "/",
    "%",
    "**",
    "instanceof",
    "in",
];

const ASSIGNMENTS: [&str; 16] = [
    "=", "+=", "-=", "*=", "/=", "%=", "**=", "<<=", ">>=", ">>>=", "&=", "|=", "^=", "&&=", "||=",
    "??=",
];

impl<'a> Parser<'a> {
    // ------------------------------------------------------------------ tokens

    fn word(&self) -> &'a str {
        &self.text[self.token.start..self.token.end]
    }

    /// Whether the next token is this sign or keyword.
    fn at(&self, wanted: &str) -> bool {
        self.word() == wanted && !matches!(self.token.kind, Kind::Text | Kind::End)
    }

    fn at_any(&self, wanted: &[&str]) -> bool {
        wanted.iter().any(|wanted| self.at(wanted))
    }

    fn at_name(&self) -> bool {
        self.token.kind == Kind::Name
    }

    fn at_end(&self) -> bool {
        self.token.kind == Kind::End
    }

    fn go_to(&mut self, place: usize) -> Done {
        self.before = place;
        self.token = lex::next(self.text, place)?;
        Ok(())
    }

    fn step(&mut self) -> Done {
        self.go_to(self.token.end)
    }

    fn eat(&mut self, wanted: &str) -> Result<bool, Problem> {
        let found = self.at(wanted);
        if found {
            self.step()?;
        }
        Ok(found)
    }

    fn need(&mut self, wanted: &str) -> Done {
        match self.eat(wanted)? {
            true => Ok(()),
            false => self.unexpected(&format!(", `{wanted}` is missing")),
        }
    }

    fn unexpected<T>(&self, more: &str) -> Result<T, Problem> {
        if self.at_end() {
            return problem(
                self.before,
                format!("the file ends too early{more}. Is a bracket not closed?"),
            );
        }
        let word: String = self.word().chars().take(40).collect();
        problem(self.token.start, format!("unexpected `{word}`{more}"))
    }

    /// The token after the next one.
    fn after(&self) -> Result<(Token, &'a str), Problem> {
        let token = lex::next(self.text, self.token.end)?;
        Ok((token, &self.text[token.start..token.end]))
    }

    /// Makes `>>` two signs, because it can end two lists of types.
    fn split(&mut self, sign: &str) {
        if self.token.kind == Kind::Sign && self.word().starts_with(sign) {
            self.token.end = self.token.start + sign.len();
        }
    }

    fn mark(&self) -> Mark {
        Mark {
            token: self.token,
            before: self.before,
            edits: self.edits.len(),
        }
    }

    fn go_back(&mut self, mark: &Mark) {
        self.token = mark.token;
        self.before = mark.before;
        self.edits.truncate(mark.edits);
    }

    fn replace(&mut self, start: usize, end: usize, new: impl Into<String>) {
        let new = new.into();
        self.edits.push(Edit { start, end, new });
    }

    fn blank(&mut self, start: usize, end: usize) {
        self.replace(start, end, "");
    }

    /// Removes something that had a line of its own. The `;` keeps the lines
    /// around it apart.
    fn blank_all(&mut self, mark: &Mark) {
        self.edits.truncate(mark.edits);
        self.replace(mark.token.start, self.before, ";");
    }

    fn only_typescript(&self, what: &str) -> Done {
        match self.typescript {
            true => Ok(()),
            false => problem(self.token.start, format!("{what} {TS_ONLY}")),
        }
    }

    /// The end of a statement.
    fn semicolon(&mut self) -> Done {
        if self.eat(";")? || self.token.newline || self.at("}") || self.at_end() {
            return Ok(());
        }
        let last = self.text[..self.before]
            .rsplit(|c: char| !c.is_alphanumeric())
            .next();
        if last == Some("await") {
            return problem(
                self.before,
                "scripts cannot wait with `await`. Use `yield` in this.task(function* () { … })",
            );
        }
        self.unexpected("")
    }

    // ------------------------------------------------------------------- types

    /// `: type`
    fn note(&mut self) -> Done {
        if !self.at(":") {
            return Ok(());
        }
        self.only_typescript("a type")?;
        let start = self.token.start;
        self.step()?;
        self.of_type()?;
        self.blank(start, self.before);
        Ok(())
    }

    fn of_type(&mut self) -> Done {
        self.type_without_choice()?;
        if self.at("extends") && !self.token.newline {
            self.step()?;
            let before = std::mem::replace(&mut self.in_extends, true);
            let limit = self.type_without_choice();
            self.in_extends = before;
            limit?;
            self.need("?")?;
            self.of_type()?;
            self.need(":")?;
            self.of_type()?;
        }
        Ok(())
    }

    fn type_without_choice(&mut self) -> Done {
        if self.at_any(&["|", "&"]) {
            self.step()?;
        }
        loop {
            self.type_part()?;
            if !self.at_any(&["|", "&"]) {
                return Ok(());
            }
            self.step()?;
        }
    }

    fn type_part(&mut self) -> Done {
        if self.at_any(&["keyof", "unique", "readonly", "asserts"]) {
            let (next, word) = self.after()?;
            let follows = matches!(next.kind, Kind::Name | Kind::Text | Kind::Number)
                || matches!(word, "(" | "[" | "{");
            if follows && !next.newline && word != "is" {
                self.step()?;
                return self.type_part();
            }
        }
        if self.at("infer") {
            self.step()?;
            self.name()?;
            if self.at("extends") {
                let mark = self.mark();
                self.step()?;
                if self.type_without_choice().is_err() || (self.at("?") && !self.in_extends) {
                    self.go_back(&mark);
                }
            }
            return Ok(());
        }
        if self.at_any(&["new", "abstract"]) {
            let abstract_first = self.at("abstract");
            self.step()?;
            if abstract_first && self.at("new") {
                self.step()?;
            }
        }
        if self.at("<") {
            self.type_parameters()?;
            self.skip_brackets()?;
            self.need("=>")?;
            return self.of_type();
        }
        match self.token.kind {
            Kind::Text | Kind::Number => self.step()?,
            Kind::Sign if self.at("-") => {
                self.step()?;
                self.step()?;
            }
            Kind::Sign if self.at("`") => self.template(true)?,
            Kind::Sign if self.at("(") => {
                self.skip_brackets()?;
                if self.at("=>") {
                    self.step()?;
                    return self.of_type();
                }
            }
            Kind::Sign if self.at_any(&["{", "["]) => self.skip_brackets()?,
            Kind::Name => {
                if self.eat("typeof")? && !self.at_name() {
                    return self.unexpected("");
                }
                let imported = self.at("import");
                self.step()?;
                if imported {
                    self.skip_brackets()?;
                }
                while self.eat(".")? {
                    self.name()?;
                }
                if self.at("is") && !self.token.newline {
                    self.step()?;
                    return self.of_type();
                }
                if self.at("<") && !self.token.newline {
                    self.type_arguments()?;
                }
            }
            _ => return self.unexpected(" in a type"),
        }
        while self.at("[") && !self.token.newline {
            self.skip_brackets()?;
        }
        Ok(())
    }

    /// `(…)`, `{…}` or `[…]` whose content does not matter.
    fn skip_brackets(&mut self) -> Done {
        let mut depth = 0;
        loop {
            if self.at_end() {
                return self.unexpected("");
            }
            if self.at("`") {
                self.template(true)?;
                continue;
            }
            match self.word() {
                "(" | "{" | "[" => depth += 1,
                ")" | "}" | "]" => depth -= 1,
                _ if depth == 0 => return self.unexpected(" in a type"),
                _ => {}
            }
            self.step()?;
            if depth == 0 {
                return Ok(());
            }
        }
    }

    /// `<A, B>` where they are used.
    fn type_arguments(&mut self) -> Done {
        let before = std::mem::replace(&mut self.in_extends, false);
        let result = self.type_list();
        self.in_extends = before;
        result
    }

    fn type_list(&mut self) -> Done {
        self.split("<");
        self.need("<")?;
        loop {
            self.split(">");
            if self.eat(">")? {
                return Ok(());
            }
            self.of_type()?;
            self.split(">");
            if !self.at(">") {
                self.need(",")?;
            }
        }
    }

    /// `<A extends B = C>` where they are made. Not blanked.
    fn type_parameters(&mut self) -> Done {
        self.need("<")?;
        loop {
            self.split(">");
            if self.eat(">")? {
                return Ok(());
            }
            while self.at_any(&["const", "in", "out"]) {
                self.step()?;
            }
            self.name()?;
            if self.eat("extends")? {
                self.of_type()?;
            }
            // `<T = A>` ends in one sign if the lexer sees `=>`.
            if self.eat("=")? {
                self.of_type()?;
            }
            self.split(">");
            if !self.at(">") {
                self.need(",")?;
            }
        }
    }

    fn blank_type_parameters(&mut self) -> Done {
        if self.at("<") {
            self.only_typescript("a list of types")?;
            let start = self.token.start;
            self.type_parameters()?;
            self.blank(start, self.before);
        }
        Ok(())
    }

    // ---------------------------------------------------- names and parameters

    fn name(&mut self) -> Result<&'a str, Problem> {
        if !self.at_name() {
            return self.unexpected(", a name is missing");
        }
        let name = self.word();
        self.step()?;
        Ok(name)
    }

    /// A name, or `{ a, b: c }` or `[a, b]`. Collects the new names.
    fn target(&mut self, names: &mut Vec<String>) -> Done {
        if self.eat("[")? {
            while !self.eat("]")? {
                if self.eat(",")? {
                    continue;
                }
                self.eat("...")?;
                self.target_with_usual(names)?;
                if !self.at("]") {
                    self.need(",")?;
                }
            }
        } else if self.eat("{")? {
            while !self.eat("}")? {
                if self.eat("...")? {
                    self.target(names)?;
                } else if self.at_name() && self.after()?.1 != ":" {
                    self.target_with_usual(names)?;
                } else {
                    self.key()?;
                    self.need(":")?;
                    self.target_with_usual(names)?;
                }
                if !self.at("}") {
                    self.need(",")?;
                }
            }
        } else {
            if self.at_name() && RESERVED.contains(&self.word()) {
                return self.unexpected(", a name is missing");
            }
            names.push(self.name()?.to_string());
        }
        Ok(())
    }

    fn target_with_usual(&mut self, names: &mut Vec<String>) -> Done {
        self.target(names)?;
        if self.eat("=")? {
            self.inside(Self::assignment)?;
        }
        Ok(())
    }

    /// Runs `body` where `in` and `:` have their usual meaning again.
    fn inside<R>(&mut self, body: impl FnOnce(&mut Self) -> R) -> R {
        let (no_in, in_choice) = (self.no_in, self.in_choice);
        (self.no_in, self.in_choice) = (false, false);
        let result = body(self);
        (self.no_in, self.in_choice) = (no_in, in_choice);
        result
    }

    fn parameters(&mut self) -> Done {
        self.need("(")?;
        while !self.eat(")")? {
            if self.at("this") {
                self.only_typescript("a type for `this`")?;
                let start = self.token.start;
                self.step()?;
                self.note()?;
                self.eat(",")?;
                self.blank(start, self.before);
                continue;
            }
            if self.at_any(&["public", "private", "protected", "readonly", "override"]) {
                let (next, word) = self.after()?;
                if next.kind == Kind::Name || matches!(word, "{" | "[") {
                    let word = self.word();
                    return problem(
                        self.token.start,
                        format!("`{word}` cannot be used here. Write the field into the class, and set it in the constructor"),
                    );
                }
            }
            self.eat("...")?;
            self.target(&mut Vec::new())?;
            if self.at("?") {
                self.only_typescript("`?` after a name")?;
                self.blank(self.token.start, self.token.end);
                self.step()?;
            }
            self.note()?;
            if self.eat("=")? {
                self.inside(Self::assignment)?;
            }
            if !self.at(")") {
                self.need(",")?;
            }
        }
        Ok(())
    }

    /// Parameters, the type of the result, and the body. Returns whether there
    /// was a body.
    fn function(&mut self, is_async: bool, is_generator: bool) -> Result<bool, Problem> {
        let before = (self.in_async, self.in_generator);
        (self.in_async, self.in_generator) = (is_async, is_generator);
        let result = self.inside(|this| {
            this.blank_type_parameters()?;
            this.parameters()?;
            this.note()?;
            if !this.at("{") && this.typescript {
                this.semicolon()?;
                return Ok(false);
            }
            this.block()?;
            Ok(true)
        });
        (self.in_async, self.in_generator) = before;
        result
    }

    // ------------------------------------------------------------- expressions

    fn expression(&mut self) -> Done {
        self.assignment()?;
        while self.eat(",")? {
            self.assignment()?;
        }
        Ok(())
    }

    fn assignment(&mut self) -> Done {
        if self.in_generator && self.at("yield") {
            self.step()?;
            if self.at("*") {
                self.step()?;
            } else if self.token.newline
                || self.at_end()
                || self.at_any(&[")", "]", "}", ",", ";", ":", "in"])
            {
                return Ok(());
            }
            return self.assignment();
        }
        if self.arrow()? {
            return Ok(());
        }
        self.operators()?;
        if self.at("?") {
            self.step()?;
            let (no_in, in_choice) = (self.no_in, self.in_choice);
            (self.no_in, self.in_choice) = (false, true);
            let middle = self.assignment();
            (self.no_in, self.in_choice) = (no_in, in_choice);
            middle?;
            self.need(":")?;
            return self.assignment();
        }
        if self.token.kind == Kind::Sign && self.at_any(&ASSIGNMENTS) {
            self.step()?;
            return self.assignment();
        }
        Ok(())
    }

    /// Reads an arrow function if there is one.
    fn arrow(&mut self) -> Result<bool, Problem> {
        let start = self.token.start;
        let possible = self.at_name() || self.at_any(&["(", "<"]);
        if !possible || self.not_arrows.contains(&start) {
            return Ok(false);
        }
        let mark = self.mark();
        let mut is_async = false;
        if self.at("async") {
            let (next, word) = self.after()?;
            if !next.newline && (next.kind == Kind::Name || matches!(word, "(" | "<")) {
                if word == "function" {
                    return Ok(false);
                }
                is_async = true;
                self.step()?;
            }
        }
        if self.at_name() {
            let (next, word) = self.after()?;
            if word != "=>" || next.newline {
                self.go_back(&mark);
                return Ok(false);
            }
            self.step()?;
            self.step()?;
            self.arrow_body(is_async)?;
            return Ok(true);
        }
        // Only what follows the brackets tells what they are.
        let typed = match self.inside(Self::arrow_head) {
            Ok(typed) => typed,
            Err(problem) => {
                // The one mistake that would otherwise get a confusing text.
                if problem.text.contains("Write the field into the class") {
                    return Err(problem);
                }
                self.not_arrows.insert(start);
                self.go_back(&mark);
                return Ok(false);
            }
        };
        self.arrow_body(is_async)?;
        if typed && self.in_choice && !self.at(":") {
            // `a ? (b) : c => d`: the `:` belonged to the `?`.
            self.not_arrows.insert(start);
            self.go_back(&mark);
            return Ok(false);
        }
        Ok(true)
    }

    /// `(a, b) =>`. Returns whether the result has a type.
    fn arrow_head(&mut self) -> Result<bool, Problem> {
        self.blank_type_parameters()?;
        self.parameters()?;
        let bracket = self.before - 1;
        let typed = self.at(":");
        if typed {
            let start = self.token.start;
            self.note()?;
            // The arrow has to be on the same line as the bracket.
            if self.text[bracket..self.token.start].contains('\n') {
                self.edits.pop();
                self.blank(bracket, bracket + 1);
                self.replace(start, self.before, "\n)");
            }
        }
        if self.token.newline {
            return self.unexpected("");
        }
        self.need("=>")?;
        Ok(typed)
    }

    fn arrow_body(&mut self, is_async: bool) -> Done {
        let before = (self.in_async, self.in_generator);
        (self.in_async, self.in_generator) = (is_async, false);
        let result = match self.at("{") {
            true => self.inside(Self::block),
            false => self.assignment(),
        };
        (self.in_async, self.in_generator) = before;
        result
    }

    /// Values with signs between them. Their order does not matter here.
    fn operators(&mut self) -> Done {
        loop {
            self.with_signs()?;
            while self.typescript && !self.token.newline && self.at_any(&["as", "satisfies"]) {
                let start = self.token.start;
                self.step()?;
                self.of_type()?;
                // Without the type, the next line would go on with this one.
                let apart = self.token.newline && self.at_any(&["(", "[", "`"]);
                self.replace(start, self.before, if apart { ";" } else { "" });
            }
            if !self.at_any(&OPERATORS) || (self.no_in && self.at("in")) {
                return Ok(());
            }
            self.step()?;
        }
    }

    fn with_signs(&mut self) -> Done {
        loop {
            let sign = self.at_any(&["+", "-", "!", "~", "++", "--"])
                || self.at_any(&["typeof", "void", "delete"])
                || (self.in_async && self.at("await"));
            if !sign {
                return self.value();
            }
            self.step()?;
        }
    }

    /// Something, and whatever is called or read on it.
    fn value(&mut self) -> Done {
        if self.at("new") {
            self.step()?;
            if self.eat(".")? {
                self.name()?;
            } else {
                return self.value();
            }
        } else {
            self.single()?;
        }
        loop {
            if self.at(".") {
                self.step()?;
                match self.token.kind {
                    Kind::Name | Kind::Private => self.step()?,
                    _ => return self.unexpected(""),
                }
            } else if self.at("?.") {
                self.step()?;
                if matches!(self.token.kind, Kind::Name | Kind::Private) {
                    self.step()?;
                } else if self.at("<") {
                    self.called_with_types()?;
                } else if !self.at_any(&["(", "[", "`"]) {
                    return self.unexpected("");
                }
            } else if self.at("[") {
                self.step()?;
                self.inside(Self::expression)?;
                self.need("]")?;
            } else if self.at("(") {
                self.arguments()?;
            } else if self.at("`") {
                self.template(false)?;
            } else if self.typescript && self.at("!") && !self.token.newline {
                self.blank(self.token.start, self.token.end);
                self.step()?;
            } else if self.typescript && self.at_any(&["<", "<<"]) {
                if !self.called_with_types()? {
                    return Ok(());
                }
            } else {
                if self.at_any(&["++", "--"]) && !self.token.newline {
                    self.step()?;
                }
                return Ok(());
            }
        }
    }

    /// `<A, B>` before a call. Returns whether it was one, and not "less than".
    fn called_with_types(&mut self) -> Result<bool, Problem> {
        let mark = self.mark();
        let start = self.token.start;
        let good = self.type_arguments().is_ok()
            && (self.token.newline
                || self.at_end()
                || self.at_any(&[
                    "(",
                    "`",
                    ")",
                    "]",
                    ",",
                    ";",
                    ":",
                    "}",
                    "{",
                    ".",
                    "?.",
                    "=",
                    "==",
                    "===",
                    "!=",
                    "!==",
                    "&&",
                    "||",
                    "??",
                    "|",
                    "&",
                    "^",
                    "?",
                    "implements",
                ]));
        match good {
            true => self.blank(start, self.before),
            false => self.go_back(&mark),
        }
        Ok(good)
    }

    fn arguments(&mut self) -> Done {
        self.need("(")?;
        self.inside(|this| {
            while !this.eat(")")? {
                this.eat("...")?;
                this.assignment()?;
                if !this.at(")") {
                    this.need(",")?;
                }
            }
            Ok(())
        })
    }

    /// From one ` to the other.
    fn template(&mut self, of_types: bool) -> Done {
        let mut place = self.token.end;
        loop {
            let (end, goes_on) = lex::template(self.text, place)?;
            self.go_to(end)?;
            if !goes_on {
                return Ok(());
            }
            match of_types {
                true => self.of_type()?,
                false => self.inside(Self::expression)?,
            }
            if !self.at("}") {
                return self.unexpected(", `}` is missing");
            }
            place = self.token.end;
        }
    }

    fn single(&mut self) -> Done {
        match self.token.kind {
            Kind::Number | Kind::Text | Kind::Private => return self.step(),
            Kind::End => return self.unexpected(""),
            Kind::Name => {}
            Kind::Sign => {
                return match self.word() {
                    "(" => {
                        self.step()?;
                        self.inside(Self::expression)?;
                        self.need(")")
                    }
                    "[" => {
                        self.step()?;
                        self.inside(|this| {
                            while !this.eat("]")? {
                                if this.eat(",")? {
                                    continue;
                                }
                                this.eat("...")?;
                                this.assignment()?;
                                if !this.at("]") {
                                    this.need(",")?;
                                }
                            }
                            Ok(())
                        })
                    }
                    "{" => self.inside(Self::object),
                    "`" => self.template(false),
                    "/" | "/=" => {
                        let end = lex::regex(self.text, self.token.start)?;
                        self.go_to(end)
                    }
                    "<" if self.typescript => problem(
                        self.token.start,
                        "write `value as Type` instead of `<Type>value`",
                    ),
                    "@" => problem(self.token.start, "scripts cannot use decorators"),
                    _ => self.unexpected(""),
                };
            }
        }
        match self.word() {
            "function" => {
                self.step()?;
                self.function_value(false)
            }
            "async" => {
                let (next, word) = self.after()?;
                self.step()?;
                if word == "function" && !next.newline {
                    self.step()?;
                    return self.function_value(true);
                }
                Ok(())
            }
            "class" => self.class().map(|_| ()),
            "import" => problem(
                self.token.start,
                "scripts can only use `import` at the top of a file, not as a function",
            ),
            word if RESERVED.contains(&word) => self.unexpected(""),
            _ => self.step(),
        }
    }

    /// After the word `function`, as part of an expression.
    fn function_value(&mut self, is_async: bool) -> Done {
        let is_generator = self.eat("*")?;
        if self.at_name() {
            self.step()?;
        }
        match self.function(is_async, is_generator)? {
            true => Ok(()),
            false => self.unexpected(", `{` is missing"),
        }
    }

    /// The name of a property.
    fn key(&mut self) -> Done {
        match self.token.kind {
            Kind::Name | Kind::Private | Kind::Text | Kind::Number => self.step(),
            _ if self.at("[") => {
                self.step()?;
                self.inside(Self::assignment)?;
                self.need("]")
            }
            _ => self.unexpected(""),
        }
    }

    /// Whether the next word, such as `static`, says something about the
    /// property after it, and is not its name.
    fn is_about_next(&self) -> Result<bool, Problem> {
        let (next, word) = self.after()?;
        Ok(match next.kind {
            Kind::End => false,
            Kind::Sign => matches!(word, "[" | "*" | "{") && !(word == "{" && !self.at("static")),
            _ => true,
        })
    }

    fn object(&mut self) -> Done {
        self.need("{")?;
        while !self.eat("}")? {
            if self.eat("...")? {
                self.assignment()?;
            } else {
                let mut is_async = false;
                if self.at_any(&["get", "set", "async"]) && self.is_about_next()? {
                    is_async = self.at("async");
                    self.step()?;
                }
                let is_generator = self.eat("*")?;
                self.key()?;
                if self.at_any(&["(", "<"]) {
                    if !self.function(is_async, is_generator)? {
                        return self.unexpected(", `{` is missing");
                    }
                } else if self.at_any(&[":", "="]) {
                    self.step()?;
                    self.assignment()?;
                }
            }
            if !self.at("}") {
                self.need(",")?;
            }
        }
        Ok(())
    }

    // ----------------------------------------------------------------- classes

    /// From the word `class` on. Returns its name.
    fn class(&mut self) -> Result<Option<String>, Problem> {
        self.need("class")?;
        let mut name = None;
        if self.at_name() && !self.at_any(&["extends", "implements"]) {
            name = Some(self.name()?.to_string());
        }
        self.blank_type_parameters()?;
        if self.eat("extends")? {
            self.inside(Self::value)?;
            // `extends Base<T>` without brackets for a call.
            if self.typescript && self.at("<") {
                let start = self.token.start;
                self.type_arguments()?;
                self.blank(start, self.before);
            }
        }
        if self.at("implements") {
            self.only_typescript("`implements`")?;
            let start = self.token.start;
            self.step()?;
            self.of_type()?;
            while self.eat(",")? {
                self.of_type()?;
            }
            self.blank(start, self.before);
        }
        self.need("{")?;
        self.inside(|this| {
            while !this.eat("}")? {
                this.member()?;
            }
            Ok(())
        })?;
        Ok(name)
    }

    fn member(&mut self) -> Done {
        if self.eat(";")? {
            return Ok(());
        }
        if self.at("@") {
            return problem(self.token.start, "scripts cannot use decorators");
        }
        let start = self.mark();
        let (mut is_async, mut hidden) = (false, false);
        let mut types = None;
        while self.at_name() && self.is_about_next()? {
            match self.word() {
                "static" => {
                    self.step()?;
                    if self.at("{") {
                        return self.block();
                    }
                }
                "async" | "get" | "set" => {
                    is_async |= self.at("async");
                    self.step()?;
                }
                "public" | "private" | "protected" | "readonly" | "override" | "abstract"
                | "declare" => {
                    self.only_typescript(&format!("`{}`", self.word()))?;
                    hidden |= self.at_any(&["abstract", "declare"]);
                    types = Some(self.edits.len());
                    self.blank(self.token.start, self.token.end);
                    self.step()?;
                }
                _ => break,
            }
        }
        // `[name: string]: number`
        if self.typescript && self.at("[") {
            let mark = self.mark();
            self.step()?;
            if self.at_name() && self.after()?.1 == ":" {
                self.go_back(&mark);
                self.skip_brackets()?;
                self.note()?;
                self.semicolon()?;
                self.blank_all(&start);
                return Ok(());
            }
            self.go_back(&mark);
        }
        if let (Some(edit), true) = (types, self.at_any(&["[", "*"])) {
            // Without the word, this would go on with the line above.
            self.edits[edit].new = ";".into();
        }
        let is_generator = self.eat("*")?;
        self.key()?;
        let edits = self.edits.len();
        if self.typescript && self.at_any(&["?", "!"]) {
            self.blank(self.token.start, self.token.end);
            self.step()?;
        }
        if self.at_any(&["(", "<"]) {
            hidden |= !self.function(is_async, is_generator)?;
        } else {
            self.note()?;
            if self.eat("=")? {
                let before = (self.in_async, self.in_generator);
                (self.in_async, self.in_generator) = (false, false);
                self.assignment()?;
                (self.in_async, self.in_generator) = before;
            } else if self.edits.len() > edits {
                // A field named `set` would go on with the next line.
                if let Some(last) = self.edits.last_mut() {
                    last.new = ";".into();
                }
            }
            self.semicolon()?;
        }
        if hidden {
            self.blank_all(&start);
        }
        Ok(())
    }

    // -------------------------------------------------------------- statements

    fn block(&mut self) -> Done {
        self.need("{")?;
        while !self.eat("}")? {
            self.statement(false)?;
        }
        Ok(())
    }

    /// `(…)` after `if` and others.
    fn condition(&mut self) -> Done {
        self.need("(")?;
        self.expression()?;
        self.need(")")
    }

    fn statement(&mut self, outside: bool) -> Done {
        if self.token.kind != Kind::Name {
            return match self.word() {
                "{" => self.block(),
                ";" => self.step(),
                "@" => problem(self.token.start, "scripts cannot use decorators"),
                _ if self.at_end() => self.unexpected(""),
                _ => {
                    self.expression()?;
                    self.semicolon()
                }
            };
        }
        if self.typescript && self.types_only()? {
            return Ok(());
        }
        match self.word() {
            "var" | "let" | "const" => {
                let changeable = !self.at("const");
                let names = self.variables()?;
                self.semicolon()?;
                if outside && changeable {
                    self.changeable.extend(names);
                }
                Ok(())
            }
            "function" => self.function_statement().map(|_| ()),
            "async" if self.after()?.1 == "function" => self.function_statement().map(|_| ()),
            "class" => self.class().map(|_| ()),
            "if" => {
                self.step()?;
                self.condition()?;
                self.statement(false)?;
                if self.eat("else")? {
                    self.statement(false)?;
                }
                Ok(())
            }
            "for" => self.for_loop(),
            "while" | "with" => {
                self.step()?;
                self.condition()?;
                self.statement(false)
            }
            "do" => {
                self.step()?;
                self.statement(false)?;
                self.need("while")?;
                self.condition()?;
                self.eat(";")?;
                Ok(())
            }
            "switch" => {
                self.step()?;
                self.condition()?;
                self.need("{")?;
                while !self.eat("}")? {
                    if self.eat("case")? {
                        self.expression()?;
                        self.need(":")?;
                    } else if self.eat("default")? {
                        self.need(":")?;
                    } else {
                        self.statement(false)?;
                    }
                }
                Ok(())
            }
            "try" => {
                self.step()?;
                self.block()?;
                if self.eat("catch")? {
                    if self.eat("(")? {
                        self.target(&mut Vec::new())?;
                        self.note()?;
                        self.need(")")?;
                    }
                    self.block()?;
                }
                if self.eat("finally")? {
                    self.block()?;
                }
                Ok(())
            }
            "return" | "throw" => {
                self.step()?;
                if !(self.token.newline || self.at_any(&[";", "}"]) || self.at_end()) {
                    self.expression()?;
                }
                self.semicolon()
            }
            "break" | "continue" | "debugger" => {
                self.step()?;
                if self.at_name() && !self.token.newline {
                    self.step()?;
                }
                self.semicolon()
            }
            "import" if !matches!(self.after()?.1, "(" | ".") => match outside {
                true => self.import(),
                false => problem(self.token.start, "`import` belongs to the top of the file"),
            },
            "export" => match outside {
                true => self.export(),
                false => problem(self.token.start, "`export` cannot be inside of something"),
            },
            _ if self.after()?.1 == ":" => {
                self.step()?;
                self.step()?;
                self.statement(false)
            }
            _ => {
                self.expression()?;
                self.semicolon()
            }
        }
    }

    /// `let a = 1, { b } = c`, without the end. Returns the new names.
    fn variables(&mut self) -> Result<Vec<String>, Problem> {
        self.step()?;
        let mut names = Vec::new();
        loop {
            self.target(&mut names)?;
            if self.typescript && self.at("!") {
                self.blank(self.token.start, self.token.end);
                self.step()?;
            }
            self.note()?;
            if self.eat("=")? {
                self.assignment()?;
            }
            if !self.eat(",")? {
                return Ok(names);
            }
        }
    }

    fn for_loop(&mut self) -> Done {
        self.step()?;
        if self.in_async {
            self.eat("await")?;
        }
        self.need("(")?;
        self.no_in = true;
        let first = if self.at_any(&["var", "let", "const"]) {
            self.variables().map(|_| ())
        } else if self.at(";") {
            Ok(())
        } else {
            self.expression()
        };
        self.no_in = false;
        first?;
        if self.at_any(&["of", "in"]) {
            self.step()?;
            self.expression()?;
        } else {
            self.need(";")?;
            if !self.at(";") {
                self.expression()?;
            }
            self.need(";")?;
            if !self.at(")") {
                self.expression()?;
            }
        }
        self.need(")")?;
        self.statement(false)
    }

    /// Returns its name.
    fn function_statement(&mut self) -> Result<Option<String>, Problem> {
        let start = self.mark();
        let is_async = self.eat("async")?;
        self.need("function")?;
        let is_generator = self.eat("*")?;
        let name = match self.at_name() {
            true => Some(self.name()?.to_string()),
            false => None,
        };
        if !self.function(is_async, is_generator)? {
            // Only says which types it takes.
            self.blank_all(&start);
        }
        Ok(name)
    }

    /// Reads and removes a statement that only TypeScript has.
    fn types_only(&mut self) -> Result<bool, Problem> {
        let (next, word) = self.after()?;
        if next.newline || !matches!(next.kind, Kind::Name | Kind::Text) {
            return Ok(false);
        }
        let start = self.mark();
        let not_erasable = |what: &str, instead: &str| {
            problem(
                self.token.start,
                format!("{what} cannot be used, because it is more than a type. {instead}"),
            )
        };
        const TRY_OBJECT: &str = "Use `const Name = { A: \"a\" } as const`";
        match self.word() {
            "interface" => {
                self.step()?;
                self.name()?;
                if self.at("<") {
                    self.type_parameters()?;
                }
                if self.eat("extends")? {
                    self.of_type()?;
                    while self.eat(",")? {
                        self.of_type()?;
                    }
                }
                self.skip_brackets()?;
            }
            "type" => {
                self.step()?;
                self.name()?;
                if self.at("<") {
                    self.type_parameters()?;
                }
                self.need("=")?;
                self.of_type()?;
                self.semicolon()?;
            }
            "declare" => {
                self.step()?;
                if self.at_any(&["global", "module", "namespace"]) {
                    while !self.at("{") && !self.at_end() {
                        self.step()?;
                    }
                    self.skip_brackets()?;
                } else if self.at_any(&["enum"]) || (self.at("const") && self.after()?.1 == "enum")
                {
                    while !self.at("{") && !self.at_end() {
                        self.step()?;
                    }
                    self.skip_brackets()?;
                } else {
                    self.statement(false)?;
                }
            }
            "abstract" if word == "class" => {
                self.blank(self.token.start, self.token.end);
                self.step()?;
                self.class()?;
                return Ok(true);
            }
            "enum" => return not_erasable("`enum`", TRY_OBJECT),
            "const" if word == "enum" => return not_erasable("`enum`", TRY_OBJECT),
            "namespace" | "module" => {
                return not_erasable("`namespace`", "Put its content into a file of its own")
            }
            _ => return Ok(false),
        }
        self.blank_all(&start);
        Ok(true)
    }

    // ------------------------------------------------------------------- files

    fn file(&mut self) -> Done {
        // `#!/usr/bin/env node`
        let start = match self.text.starts_with("#!") {
            true => self.text.find('\n').unwrap_or(self.text.len()),
            false => 0,
        };
        self.blank(0, start);
        self.go_to(start)?;
        while !self.at_end() {
            self.statement(true)?;
        }
        Ok(())
    }

    /// The name in quotes after `from`.
    fn source(&mut self) -> Result<&'a str, Problem> {
        if self.token.kind != Kind::Text {
            return self.unexpected(", the name of a file is missing");
        }
        let source = self.word();
        self.step()?;
        if self.at("with") {
            return problem(self.token.start, "scripts can only import other scripts");
        }
        self.semicolon()?;
        Ok(source)
    }

    /// `{ a, b as c, type D }`, as pairs. Types are left out.
    fn import_list(&mut self) -> Result<Vec<(String, String)>, Problem> {
        let mut list = Vec::new();
        self.need("{")?;
        while !self.eat("}")? {
            let mut only_type = false;
            if self.typescript && self.at("type") {
                let (next, word) = self.after()?;
                // `type as b` is a value with the name `type`.
                if matches!(next.kind, Kind::Name | Kind::Text) && word != "as" {
                    only_type = true;
                    self.step()?;
                }
            }
            let quoted = |name: &str| name.trim_matches(['"', '\'']).to_string();
            if !matches!(self.token.kind, Kind::Name | Kind::Text) {
                return self.unexpected(", a name is missing");
            }
            let name = quoted(self.word());
            self.step()?;
            let mut other = name.clone();
            if self.eat("as")? {
                other = quoted(self.word());
                self.step()?;
            }
            if !only_type {
                list.push((name, other));
            }
            if !self.at("}") {
                self.need(",")?;
            }
        }
        Ok(list)
    }

    fn import(&mut self) -> Done {
        let start = self.mark();
        self.step()?;
        if self.token.kind == Kind::Text {
            let source = self.source()?;
            self.replace(
                start.token.start,
                self.before,
                format!("$import({source});"),
            );
            return Ok(());
        }
        if self.typescript && self.at("type") {
            let (_, word) = self.after()?;
            if word != "from" && word != "," {
                while self.token.kind != Kind::Text && !self.at_end() {
                    self.step()?;
                }
                self.source()?;
                self.blank_all(&start);
                return Ok(());
            }
        }
        let mut names = Vec::new();
        let mut whole = None;
        if self.at_name() {
            names.push(("default".to_string(), self.name()?.to_string()));
            if !self.at("from") {
                self.need(",")?;
            }
        }
        if self.eat("*")? {
            self.need("as")?;
            whole = Some(self.name()?);
        } else if self.at("{") {
            names.extend(self.import_list()?);
        }
        self.need("from")?;
        let source = self.source()?;
        let mut new = String::new();
        if let Some(whole) = whole {
            new += &format!("const {whole}=$import({source});");
        }
        if !names.is_empty() {
            let wanted: Vec<String> = names.iter().map(|(name, _)| format!("{name:?}")).collect();
            let own: Vec<&str> = names.iter().map(|(_, own)| own.as_str()).collect();
            let (own, wanted) = (own.join(","), wanted.join(","));
            new += &format!("const [{own}]=$import({source},[{wanted}]);");
        }
        if new.is_empty() {
            // Only types were in the list, but the file may do something.
            new = format!("$import({source});");
        }
        self.replace(start.token.start, self.before, new);
        Ok(())
    }

    fn add_export(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let (name, value) = (name.into(), value.into());
        self.exports.push(Export { name, value });
    }

    fn export(&mut self) -> Done {
        let start = self.mark();
        self.step()?;
        let from = start.token.start;
        if self.eat("default")? {
            return self.export_default(&start);
        }
        if self.eat("*")? {
            let name = match self.eat("as")? {
                true => Some(self.name()?),
                false => None,
            };
            self.need("from")?;
            let source = self.source()?;
            self.blank_all(&start);
            match name {
                Some(name) => {
                    let own = self.pass_on(source);
                    self.add_export(name, own);
                }
                None => self.passed_on.push(format!("$all({source});")),
            }
            return Ok(());
        }
        if self.at("{") {
            let list = self.import_list()?;
            if self.eat("from")? {
                let source = self.source()?;
                let own = self.pass_on(source);
                for (name, other) in list {
                    self.add_export(other, format!("{own}[{name:?}]"));
                }
            } else {
                self.semicolon()?;
                for (name, other) in list {
                    self.add_export(other, name);
                }
            }
            self.blank_all(&start);
            return Ok(());
        }
        if self.typescript && self.at("type") && matches!(self.after()?.1, "{" | "*") {
            self.step()?;
            if self.eat("*")? {
                if self.eat("as")? {
                    self.name()?;
                }
            } else {
                self.import_list()?;
            }
            if self.eat("from")? {
                self.source()?;
            } else {
                self.semicolon()?;
            }
            self.blank_all(&start);
            return Ok(());
        }
        self.blank(from, self.token.start);
        let names = match self.word() {
            "var" | "let" | "const" if self.after()?.1 != "enum" => {
                let changeable = !self.at("const");
                let names = self.variables()?;
                self.semicolon()?;
                if changeable {
                    self.changeable.extend(names.iter().cloned());
                }
                names
            }
            "class" => self.class()?.into_iter().collect(),
            "abstract" if self.typescript && self.after()?.1 == "class" => {
                self.blank(self.token.start, self.token.end);
                self.step()?;
                self.class()?.into_iter().collect()
            }
            "function" | "async" => {
                let name = self.function_statement()?;
                // Several in a row if it takes different types.
                let known = |name: &String| self.exports.iter().any(|known| known.name == *name);
                name.into_iter().filter(|name| !known(name)).collect()
            }
            _ if self.typescript && self.types_only()? => Vec::new(),
            _ => return self.unexpected(" after `export`"),
        };
        for name in names {
            self.add_export(name.clone(), name);
        }
        Ok(())
    }

    fn pass_on(&mut self, source: &str) -> String {
        self.imports += 1;
        let own = format!("$from{}", self.imports);
        self.passed_on
            .push(format!("const {own}=$import({source});"));
        own
    }

    fn export_default(&mut self, start: &Mark) -> Done {
        let (from, to) = (start.token.start, self.token.start);
        if self.typescript && self.at("interface") {
            self.types_only()?;
            self.blank_all(start);
            return Ok(());
        }
        let is_abstract = self.typescript && self.at("abstract") && self.after()?.1 == "class";
        if is_abstract {
            self.blank(self.token.start, self.token.end);
            self.step()?;
        }
        let edits = self.edits.len();
        let is_async = self.at("async") && self.after()?.1 == "function";
        let name = if self.at("class") {
            self.class()?
        } else if self.at("function") || is_async {
            self.function_statement()?
        } else {
            self.assignment()?;
            self.semicolon()?;
            None
        };
        match name {
            Some(name) => {
                self.blank(from, to);
                if !self.exports.iter().any(|known| known.name == "default") {
                    self.add_export("default", name);
                }
            }
            None if self.edits.get(edits).is_some_and(|edit| edit.start == to) => {
                // `export default function (a: number): void;`
                self.blank(from, to);
            }
            None => {
                self.replace(from, to, "const $default=");
                self.replace(self.before, self.before, ";");
                self.add_export("default", "$default");
            }
        }
        Ok(())
    }

    /// Puts the changes into the text.
    fn finish(mut self) -> String {
        // Those that belong to a larger change are already gone, or inside of
        // it, as for parameters named `this`.
        self.edits
            .sort_by_key(|edit| (edit.start, std::cmp::Reverse(edit.end)));
        let mut code = String::with_capacity(self.text.len() + 200);
        if !self.exports.is_empty() {
            let line = |export: &Export| format!("{:?}:()=>{}", export.name, export.value);
            let all: Vec<String> = self.exports.iter().map(line).collect();
            let changeable = |export: &&Export| self.changeable.contains(&export.value);
            let changeable = self.exports.iter().filter(changeable);
            let changeable: Vec<String> = changeable.map(|e| format!("{:?}", e.name)).collect();
            code += &format!("$export({{{}}},[{}]);", all.join(","), changeable.join(","));
        }
        self.passed_on.iter().for_each(|line| code += line);
        let mut done = 0;
        for edit in &self.edits {
            if edit.start < done {
                continue;
            }
            let old = &self.text[edit.start..edit.end];
            code += &self.text[done..edit.start];
            let lines = old.matches('\n').count();
            match edit.new.strip_prefix('\n') {
                // First the lines, then the text.
                Some(new) => {
                    code.extend(std::iter::repeat_n('\n', lines));
                    code += new;
                }
                None if lines == 0 && edit.new.len() <= old.len() => {
                    // Keeps the columns too.
                    code += &edit.new;
                    code.extend(std::iter::repeat_n(' ', old.len() - edit.new.len()));
                }
                None => {
                    code += &edit.new;
                    code.extend(std::iter::repeat_n('\n', lines));
                }
            }
            done = edit.end;
        }
        code += &self.text[done..];
        code
    }
}
