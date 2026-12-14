import { useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  APP_COMPANY,
  APP_DEVELOPER,
  APP_NAME,
  APP_VERSION,
  APP_WEBSITE,
  IS_TAURI,
} from "../lib/constants";
import { QuickletMark } from "./icons";

export function AboutSection() {
  const [linkError, setLinkError] = useState<string | null>(null);

  const openWebsite = async () => {
    setLinkError(null);
    try {
      if (IS_TAURI) {
        await openUrl(APP_WEBSITE);
      } else {
        window.open(APP_WEBSITE, "_blank", "noopener,noreferrer");
      }
    } catch (error) {
      setLinkError(String(error));
    }
  };

  return (
    <div>
      <div className="about-hero">
        <span className="about-logo">
          <QuickletMark className="h-14 w-14" />
        </span>
        <h3 className="mt-3 text-lg font-semibold tracking-tight text-white">
          {APP_NAME}
        </h3>
        <p className="mt-0.5 text-[11px] font-medium text-white/50">
          Version {APP_VERSION}
        </p>
        <p className="mt-2 max-w-[280px] text-[11px] leading-relaxed text-white/45">
          Desktop utility for file conversion and PDF operations.
        </p>
      </div>

      <dl className="about-details">
        <div className="about-detail-row">
          <dt>Developed by</dt>
          <dd>{APP_DEVELOPER}</dd>
        </div>
        <div className="about-detail-row">
          <dt>Product of</dt>
          <dd>{APP_COMPANY}</dd>
        </div>
        <div className="about-detail-row">
          <dt>Website</dt>
          <dd>
            <button
              type="button"
              className="about-link"
              onClick={() => void openWebsite()}
            >
              {APP_WEBSITE.replace(/^https?:\/\//, "")}
            </button>
          </dd>
        </div>
      </dl>

      {linkError && (
        <p
          role="alert"
          className="mt-2 max-h-16 overflow-y-auto text-center text-[10px] break-words text-red-300/90 [overflow-wrap:anywhere]"
        >
          {linkError}
        </p>
      )}
    </div>
  );
}
