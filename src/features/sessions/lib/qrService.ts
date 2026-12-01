/**
 * Thin service layer that communicates with Rust-backed Tauri commands
 * for QR challenge management in the Phase 1 attendance engine.
 *
 * All functions invoke Tauri commands and return strongly-typed results.
 * Errors are thrown as strings so callers can display user-friendly messages.
 */

import { invoke } from "@tauri-apps/api/core";
import type { Session } from "./sessionModel";

export interface QrChallengePayload {
  v: number;
  sid: string;
  cid: string;
  iat: number;
  exp: number;
  sig: string;
}

export interface QrChallengeResponse {
  challenge_id: string;
  session_id: string;
  payload: QrChallengePayload;
  qr_content: string;
  issued_at: string;
  expires_at: string;
  ttl_seconds: number;
}

export interface QrChallengeExpiryResponse {
  session_id: string;
  challenge_id: string | null;
  issued_at: string | null;
  expires_at: string | null;
  ttl_seconds: number;
  seconds_remaining: number;
  is_expired: boolean;
  is_active: boolean;
}

export interface QrChallengeInvalidationResponse {
  session_id: string;
  invalidated_count: number;
}

/**
 * Get the currently active (In Progress) session, if any.
 */
export async function getActiveSession(): Promise<Session | null> {
  const row: Session | null = await invoke("get_active_session");
  return row;
}

/**
 * Get or create the current valid QR challenge for a session.
 * Only works for sessions in the In Progress state.
 */
export async function getQrChallenge(
  sessionId: string
): Promise<QrChallengeResponse> {
  return invoke("get_qr_challenge", { session_id: sessionId });
}

/**
 * Get challenge expiry information for a session.
 */
export async function getQrChallengeExpiry(
  sessionId: string
): Promise<QrChallengeExpiryResponse> {
  return invoke("get_qr_challenge_expiry", { session_id: sessionId });
}

/**
 * Invalidate all active QR challenges for a session.
 */
export async function invalidateQrChallenge(
  sessionId: string
): Promise<QrChallengeInvalidationResponse> {
  return invoke("invalidate_qr_challenge", { session_id: sessionId });
}
