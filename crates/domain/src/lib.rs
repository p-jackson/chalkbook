//! Chalkbook's domain.
//!
//! [`model`] holds value types with only constructors, accessors and display
//! formatting. Computations are free functions in sibling modules, never methods
//! on model types, so `ui` (which may import only `domain::model`) can't call them.

pub mod account;
pub mod clock;
pub mod invite;
pub mod login;
pub mod model;
