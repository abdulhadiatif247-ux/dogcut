//! DogCut editing engine.
//!
//! This crate has no window, no buttons and no operating-system UI. It owns the
//! project model, media preparation, preview compositing, audio mixing and MP4
//! export. A desktop or Android front end can reuse it.

pub mod anim;
pub mod captions;
pub mod effects;
pub mod filters;
pub mod stickers;
pub mod tileart;
pub mod transitions;
pub mod art;
pub mod audio;
pub mod export;
pub mod keyer;
pub mod library;
pub mod media;
pub mod model;
pub mod preview;
pub mod process;
pub mod selftest;
pub mod tools;


pub use media::MediaTools;
pub use model::*;
