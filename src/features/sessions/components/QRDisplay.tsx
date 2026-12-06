import { useEffect, useState } from "react";
import QRCode from "qrcode";
import { Button } from "@fluentui/react-components";
import { MaximizeRegular } from "@fluentui/react-icons";
import type { QrChallengeResponse } from "../lib/qrService";

interface Props {
  challenge: QrChallengeResponse | null;
  secondsRemaining: number;
  sessionName: string;
  sectionName?: string;
  paused: boolean;
  mode: "standard" | "fullscreen";
  onToggleFullscreen: () => void;
  onExitFullscreen: () => void;
}

export default function QRDisplay({ challenge, secondsRemaining, sessionName, sectionName, paused, mode,
  onToggleFullscreen, onExitFullscreen }: Props) {
  const [rendered, setRendered] = useState<{ id: string; image: string }>();
  const [failed, setFailed] = useState(false);
  const fullscreen = mode === "fullscreen";

  useEffect(() => {
    if (!challenge) return;
    let current = true;
    setFailed(false);
    void QRCode.toDataURL(challenge.qr_content, { width: 768, margin: 4 }).then((image) => {
      if (current) setRendered({ id: challenge.challenge_id, image });
    }).catch(() => { if (current) setFailed(true); });
    return () => { current = false; };
  }, [challenge]);

  const valid = !paused && !failed && rendered && rendered.id === challenge?.challenge_id && secondsRemaining > 0;

  return <section className={fullscreen ? "rollcall-projection" : "rollcall-qr"} aria-label="Attendance QR code">
    {fullscreen && <header><h1>{sessionName}</h1>{sectionName && <p>{sectionName}</p>}</header>}
    {valid ? <img className="rollcall-qr-image" src={rendered.image} alt="Scan the attendance QR code" />
      : <p role="status">{paused ? "Session paused" : failed ? "The QR could not be displayed." : "Waiting for the next code"}</p>}
    {valid && <p className="rollcall-qr-countdown">Refreshes in {secondsRemaining}s</p>}
    {fullscreen ? <Button appearance="subtle" onClick={onExitFullscreen}>Exit projection</Button>
      : <Button appearance="outline" icon={<MaximizeRegular />} disabled={paused} onClick={onToggleFullscreen}>Project QR</Button>}
  </section>;
}
