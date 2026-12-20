//! Concrete provider adapters. Provider-specific wire formats stay at this boundary.
mod nvidia;
mod openrouter;

pub use nvidia::NvidiaProvider;
pub use openrouter::OpenRouterProvider;
