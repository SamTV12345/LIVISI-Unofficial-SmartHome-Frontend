//! What a receiver board and the gateway have in common: the packets of the devices ([`frame`]) and
//! the encrypted connection on which the board hands them over ([`link`]).
#![no_std]

extern crate alloc;

pub mod frame;
pub mod link;
