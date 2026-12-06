//! Database module for RollCall.
//!
//! Provides SQLite-backed persistence for offline-first attendance management.
//! Contains connection management, schema migration, data models, and repository.

pub mod connection;
pub mod dpapi_helper;
pub mod enrollment;
pub mod models;
pub mod phone_checkin;
pub mod qr_challenge;
pub mod repository;
pub mod schema;
pub mod session_repository;
pub mod session_location;
pub mod transport_models;
pub mod workstation_identity;
pub mod attendance_verification;

#[cfg(test)]
mod schema_tests;

pub mod sections;
