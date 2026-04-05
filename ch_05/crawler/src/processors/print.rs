use std::fmt::Debug;
use super::Processor;
use crate::Error;

pub struct PrintProcessor;

impl<T: Send + Debug> Processor<T> for PrintProcessor {
    async fn process(&self, item: T) -> Result<(), Error> {
        println!("{:?}", item);
        Ok(())
    }
}