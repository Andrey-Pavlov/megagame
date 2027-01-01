//! A street scene: a person with a rifle, a car and a brick house. No graphics.

pub mod air;
pub mod arms;
pub mod blind;
pub mod brain;
pub mod build;
mod crumbs;
pub mod drapes;
pub mod eye;
pub mod feet;
pub mod fall;
pub mod fire;
pub mod folk;
pub mod hold;
pub mod human;
pub mod kit;
pub mod mend;
mod rest;
pub mod toss;
pub mod scene;
pub mod sense;
pub mod stains;
pub mod wood;
pub mod world;

pub use world::{Command, World};
