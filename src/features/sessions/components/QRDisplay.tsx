/**
 * QRDisplay — Renders a QR code for the current challenge.
 *
 * Supports two modes:
 *   - Standard: inline within the active session view
 *   - Full-screen: maximized QR for long-range scanning (up to 20m)
 *
 * Uses black modules on a white background with a proper quiet zone.
 * No logos, decorative styling, or gradients.
 */

import { useEffect, useRef, useCallback } from "react";
import QRCode from "qrcode";
import { Button } from "@fluentui/react-components";
import { MaximizeRegular } from "@fluentui/react-icons";
import type { QrChallengeResponse } from "../lib/qrService";

interface QRDisplayProps {
  challenge: QrChallengeResponse | null;
  secondsRemaining: number;
  isExpired: boolean;
  mode: "standard" | "fullscreen";
  onToggleFullscreen: () => void;
  onExitFullscreen: () => void;
}

export default function QRDisplay({
  challenge,
  secondsRemaining,
  isExpired,
  mode,
  onToggleFullscreen,
  onExitFullscreen,
}: QRDisplayProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const svgContainerRef = useRef<HTMLDivElement>(null);

  // Render QR code when challenge changes
  const renderQR = useCallback(async () => {
    if (!challenge) return;

    const qrContent = challenge.qr_content;

    if (mode === "fullscreen") {
      // Use SVG for sharp, high-resolution full-screen rendering
      try {
        const svg = await QRCode.toString(qrContent, {
          type: "svg",
          width: 600,
          margin: 4, // Quiet zone of 4 modules
          color: {
            dark: "#000000", // Black modules
            light: "#ffffff", // White background
          },
        });
        const svgEl = svgContainerRef.current;
        if (svgEl) {
          svgEl.innerHTML = svg;
        }
      } catch (err) {
        console.error("QR render error:", err);
      }
    } else {
      // Use canvas for standard inline rendering
      try {
        const canvas = canvasRef.current;
        if (canvas) {
          await QRCode.toCanvas(canvas, qrContent, {
            width: 240,
            margin: 4, // Quiet zone of 4 modules
            color: {
              dark: "#000000",
              light: "#ffffff",
            },
          });
        }
      } catch (err) {
        console.error("QR render error:", err);
      }
    }
  }, [challenge, mode]);

  useEffect(() => {
    renderQR();
  }, [renderQR]);

  const minutes = Math.floor(secondsRemaining / 60);
  const secs = secondsRemaining % 60;
  const countdownDisplay = `${minutes.toString().padStart(2, "0")}:${secs.toString().padStart(2, "0")}`;

  const isFullscreen = mode === "fullscreen";

  return (
    <div
      className={`qr-display qr-display--${mode}`}
      style={{
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 16,
        padding: isFullscreen ? 0 : 24,
        background: isFullscreen ? "#ffffff" : undefined,
        minHeight: isFullscreen ? "100vh" : undefined,
        width: "100%",
      }}
    >
      {isFullscreen ? (
        // Full-screen mode: maximized QR size
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            flex: 1,
            width: "100%",
            height: "100%",
            padding: 40,
            boxSizing: "border-box",
          }}
        >
          <div ref={svgContainerRef} style={{ width: "100%", maxWidth: 700 }} />
          <div style={{ marginTop: 24, textAlign: "center" }}>
            <div
              style={{
                fontSize: 32,
                fontWeight: 600,
                color: "#323130",
                marginBottom: 4,
              }}
            >
              {challenge?.payload.sid || ""}
            </div>
            <div
              style={{
                fontSize: 20,
                color: "#605e5c",
                marginBottom: 8,
              }}
            >
              Next refresh: {countdownDisplay}
            </div>
            <Button
              icon={<MaximizeRegular />}
              appearance="subtle"
              onClick={onExitFullscreen}
              title="Exit full screen"
            >
              Exit Full Screen
            </Button>
          </div>
        </div>
      ) : (
        // Standard inline mode
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            gap: 12,
            padding: 24,
            background: "#faf9f8",
            border: "1px solid #d2d2d2",
            borderRadius: 4,
            width: "100%",
            maxWidth: 320,
          }}
        >
          <canvas ref={canvasRef} width={240} height={240} />
          <div style={{ fontSize: 14, fontWeight: 600, color: "#323130" }}>
            {challenge?.payload.sid || ""}
          </div>
          <div style={{ fontSize: 12, color: "#605e5c" }}>
            Next refresh: {countdownDisplay}
          </div>
          {isExpired ? (
            <div style={{ fontSize: 12, color: "#c42b29", fontWeight: 600 }}>
              Challenge expired — refresh pending
            </div>
          ) : null}
          <div style={{ marginTop: 16, display: "flex", gap: 8, width: "100%", justifyContent: "center" }}>
            <Button
              icon={<MaximizeRegular />}
              appearance="subtle"
              onClick={onToggleFullscreen}
              disabled={isExpired}
              title="Full screen QR"
            >
              Full Screen
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
