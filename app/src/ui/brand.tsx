import calendar from "../assets/logos/calendar.svg";
import claude from "../assets/logos/claude.svg";
import context7 from "../assets/logos/context7.svg";
import drive from "../assets/logos/drive.svg";
import figma from "../assets/logos/figma.svg";
import github from "../assets/logos/github.svg";
import gmail from "../assets/logos/gmail.svg";
import linear from "../assets/logos/linear.svg";
import notion from "../assets/logos/notion.svg";
import playwright from "../assets/logos/playwright.svg";
import sentry from "../assets/logos/sentry.svg";
import slack from "../assets/logos/slack.svg";
import stripe from "../assets/logos/stripe.svg";
import type { Brand } from "../flow/connectors";

/* The logos belong to their owners; see assets/ICONS.md. */
export const LOGOS: Record<Brand, string> = {
  calendar,
  claude,
  context7,
  drive,
  figma,
  github,
  gmail,
  linear,
  notion,
  playwright,
  sentry,
  slack,
  stripe,
};

/** A company's logo, on a tile that stays light so dark marks read in both
 *  themes. The connector's name is always written beside it. */
export function BrandArt({ brand }: { brand: Brand }) {
  return (
    <span className="art art-brand" data-brand={brand} aria-hidden="true">
      <img src={LOGOS[brand]} alt="" draggable={false} />
    </span>
  );
}
