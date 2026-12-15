use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Serialize, Deserialize, Debug)]
#[serde(untagged)]
pub enum LivisResponseType<T> {
    Ok(T),
    Err(ErrorConstruct),
}

#[derive(Default, Serialize, Deserialize, Debug)]
pub struct ErrorConstruct {
    pub errorcode: i32,
    pub description: String,
    pub messages: Vec<String>,
}

impl Display for ErrorConstruct {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ErrorConstruct: errorcode: {}, description: {}, messages: {:?}",
            self.errorcode, self.description, self.messages
        )
    }
}

impl ErrorConstruct {
    /// Maps a LIVISI error code to the matching HTTP status number. The catalog follows the
    /// openHAB livisismarthome binding's `ErrorResponseDTO` (codes 1000–6002).
    pub fn http_status(&self) -> u16 {
        match self.errorcode {
            // General
            1000 => 500,
            1001 => 503,
            1002 => 408,
            1003 => 500,
            1004 => 400,
            1005 => 400,
            1006 => 503,
            1007 => 400,
            1008 => 412,
            // Authentication / authorization
            2000 => 400,
            2001 => 403,
            2002 => 403,
            2003 => 401,
            2004 => 403,
            2005 => 403,
            2006 => 409,
            2007 => 401,
            2008 => 403,
            2009 => 401,
            2010 => 403,
            2011 => 403,
            2012 => 424,
            2013 => 403,
            // Entities
            3000 => 404,
            3001 => 400,
            3002 => 409,
            3003 => 409,
            3004 => 400,
            // Products
            3500 => 403,
            3501 => 403,
            // Actions
            4000 => 400,
            4001 => 400,
            4002 => 403,
            4003 => 400,
            // Configuration
            5000 => 500,
            5001 => 409,
            5002 => 502,
            5003 => 403,
            5004 => 409,
            5005 => 403,
            5006 => 503,
            5009 => 500,
            // Smart codes
            6000 => 403,
            6001 => 400,
            6002 => 403,
            _ => 500,
        }
    }
}
