use crate::database::attendance_verification::{AttendanceRecordResult, record_attendance_verified};
use crate::database::transport_models::{
    AttendanceOutcome, AttendanceRejection, AttendanceSubmissionRequest, AttendanceSubmissionResponse,
};
use rusqlite::Connection;

/// Handles the plaintext only after it has reached the workstation.
pub fn process_phone_checkin(
    conn: &mut Connection,
    workstation_id: &str,
    hmac_secret: &[u8],
    request: &AttendanceSubmissionRequest,
) -> AttendanceSubmissionResponse {
    use AttendanceOutcome::{AlreadyCheckedIn, Recorded, Rejected, Unavailable};

    let outcome = if request.workstation_id != workstation_id {
        Rejected { reason: AttendanceRejection::WrongWorkstation }
    } else {
        let context = request.proof.context(workstation_id, hmac_secret);
        match record_attendance_verified(conn, &context) {
            Ok(AttendanceRecordResult::Recorded { checked_in_at, .. }) => Recorded { recorded_at: checked_in_at },
            Ok(AttendanceRecordResult::DuplicateAttendance { .. }) => AlreadyCheckedIn,
            Ok(AttendanceRecordResult::InvalidChallenge { .. }) => Rejected { reason: AttendanceRejection::InvalidChallenge },
            Ok(AttendanceRecordResult::InvalidDevice { .. }) => Rejected { reason: AttendanceRejection::InvalidDevice },
            Ok(AttendanceRecordResult::IneligibleAttendee { .. }) => Rejected { reason: AttendanceRejection::IneligibleAttendee },
            Ok(AttendanceRecordResult::SessionNotInProgress { .. }) => Rejected { reason: AttendanceRejection::SessionClosed },
            Ok(AttendanceRecordResult::ReplayedRequest { .. }) => Rejected { reason: AttendanceRejection::ReplayedRequest },
            Ok(AttendanceRecordResult::LocationRejected { reason }) => Rejected { reason: AttendanceRejection::Location(reason) },
            Ok(AttendanceRecordResult::DatabaseError { .. }) | Err(_) => Unavailable,
        }
    };

    AttendanceSubmissionResponse {
        request_id: request.proof.request_id.clone(),
        session_id: request.proof.session_id.clone(),
        outcome,
    }
}
