use thiserror::Error;


#[derive(Error, Debug)]
pub enum Error {
    #[error("Internal: {0}")]
    Internal(String),
    
    #[error("Invalid spider: {0}")]
    InvalidSpider(String),

    #[error("HTTP request failed: {0}")]
    HTTPRequestFailed(String),

    #[error("Channel send error: {0}")]
    ChannelSend(String),
}