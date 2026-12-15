//! Esri File Geodatabases written natively: new `.gdb` folders of feature classes and tables,
//! without GDAL. Reading them is [`crate::filegdb`]'s.
//!
//! [`write`] writes a geodatabase: `encode` lays out each `.gdbtable` and `.gdbtablx`, `system`
//! the system tables ArcGIS expects, and `spx` each feature class's spatial index.

mod encode;
mod spx;
mod system;
#[cfg(test)]
mod tests;
pub mod write;
