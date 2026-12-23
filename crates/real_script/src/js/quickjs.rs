use crate::data::Data;
pub(super) struct Host;
impl Host {
    pub fn new(_: &str, _: &[Data; 2]) -> Result<Self, String> {
        Err("not yet".into())
    }
    pub fn call(&mut self, _: &str, _: &[Data]) -> Result<Data, String> {
        Err("not yet".into())
    }
}
