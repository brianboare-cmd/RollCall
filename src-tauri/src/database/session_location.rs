//! Session attendance radius and signed phone location validation.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct SessionLocation {
    pub latitude: f64,
    pub longitude: f64,
    pub radius_meters: f64,
}

impl SessionLocation {
    pub fn load(conn: &Connection, session_id: &str) -> rusqlite::Result<Option<Self>> {
        conn.query_row(
            "SELECT latitude, longitude, radius_meters FROM session_locations WHERE session_id = ?1",
            [session_id],
            |row| Ok(Self {
                latitude: row.get(0)?,
                longitude: row.get(1)?,
                radius_meters: row.get(2)?,
            }),
        ).optional()
    }

    pub fn save(&self, conn: &Connection, session_id: &str) -> Result<(), String> {
        if !valid_coordinates(self.latitude, self.longitude)
            || !self.radius_meters.is_finite()
            || self.radius_meters <= 0.0
        {
            return Err("Enter valid coordinates and a positive radius in metres.".into());
        }

        let rows = conn
            .execute(
                "INSERT INTO session_locations (session_id, latitude, longitude, radius_meters)
             SELECT id, ?2, ?3, ?4 FROM sessions
             WHERE id = ?1 AND status IN ('Scheduled', 'In Progress', 'Paused')
             ON CONFLICT(session_id) DO UPDATE SET latitude = excluded.latitude,
               longitude = excluded.longitude, radius_meters = excluded.radius_meters",
                params![
                    session_id,
                    self.latitude,
                    self.longitude,
                    self.radius_meters
                ],
            )
            .map_err(|err| err.to_string())?;
        if rows == 0 {
            return Err(
                "Location can only be saved for a scheduled, active, or paused session.".into(),
            );
        }
        Ok(())
    }

    /// Change or clear the venue within the caller's database transaction.
    pub fn replace(
        tx: &rusqlite::Transaction<'_>,
        session_id: &str,
        location: Option<&Self>,
    ) -> Result<(), String> {
        if let Some(location) = location {
            return location.save(tx, session_id);
        }
        let editable: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions WHERE id = ?1
             AND status IN ('Scheduled', 'In Progress', 'Paused'))",
            [session_id], |row| row.get(0),
        ).map_err(|err| err.to_string())?;
        if !editable {
            return Err("Location can only be changed for a scheduled, active, or paused session.".into());
        }
        tx.execute("DELETE FROM session_locations WHERE session_id = ?1", [session_id])
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    /// v3 appends latitude, longitude and horizontal accuracy (metres) to v2.
    /// The signed timestamp at index six is the location fix's Unix time in seconds.
    pub fn check(&self, message: &[&str], now: i64) -> Result<(), LocationRejection> {
        let [
            _,
            _,
            _,
            _,
            _,
            _,
            captured_at,
            _,
            latitude,
            longitude,
            accuracy,
        ] = message
        else {
            return Err(LocationRejection::Required);
        };

        let (Ok(captured_at), Ok(latitude), Ok(longitude), Ok(accuracy)) = (
            captured_at.parse::<i64>(),
            latitude.parse::<f64>(),
            longitude.parse::<f64>(),
            accuracy.parse::<f64>(),
        ) else {
            return Err(LocationRejection::Invalid);
        };

        if !valid_coordinates(latitude, longitude) || !accuracy.is_finite() || accuracy <= 0.0 {
            return Err(LocationRejection::Invalid);
        }
        if !(now.saturating_sub(60)..=now.saturating_add(5)).contains(&captured_at) {
            return Err(LocationRejection::Stale);
        }

        let delta_lat = (latitude - self.latitude).to_radians();
        let delta_lon = (longitude - self.longitude).to_radians();
        let haversine = (delta_lat / 2.0).sin().powi(2)
            + self.latitude.to_radians().cos()
                * latitude.to_radians().cos()
                * (delta_lon / 2.0).sin().powi(2);
        let distance = 2.0 * 6_371_008.8 * haversine.clamp(0.0, 1.0).sqrt().asin();

        if distance - accuracy > self.radius_meters {
            return Err(LocationRejection::OutsideRadius);
        }
        if distance + accuracy > self.radius_meters {
            return Err(LocationRejection::InsufficientAccuracy);
        }
        Ok(())
    }
}

fn valid_coordinates(latitude: f64, longitude: f64) -> bool {
    (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocationRejection {
    Required,
    Invalid,
    Stale,
    OutsideRadius,
    InsufficientAccuracy,
}

impl LocationRejection {
    pub fn message(self) -> &'static str {
        match self {
            Self::Required => "This session requires a signed phone location.",
            Self::Invalid => "The phone location is invalid.",
            Self::Stale => "Get a fresh phone location and try again.",
            Self::OutsideRadius => "The phone is outside the attendance radius.",
            Self::InsufficientAccuracy => "Phone location is too imprecise to confirm attendance.",
        }
    }
}
