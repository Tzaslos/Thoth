mod service;
mod settings;

pub use service::{CollectionRequest, CollectionService};
pub use settings::CollectionSettings;

#[cfg(test)]
mod tests;
