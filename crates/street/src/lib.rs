//! A street scene: a person with a rifle, a car and a brick house. No graphics.

pub mod air;
pub mod arms;
pub mod build;
pub mod drapes;
pub mod fall;
pub mod fire;
pub mod folk;
pub mod hold;
mod rest;
pub mod scene;
pub mod wood;
pub mod world;

pub use world::{Command, World};
