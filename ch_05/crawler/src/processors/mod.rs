use crate::Error;
use std::future::Future;


pub mod print;
pub mod sqlite;


pub trait Processor<T: Send> : Send + Sync { 
    fn process(&self, item: T)
        -> impl Future<Output = Result<(), Error>> + Send;
}