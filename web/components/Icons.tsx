import { useId } from "react";
// Simple line icons for the phone tab bar (drawn here, no icon library needed).

const base = { width: 24, height: 24, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round", strokeLinejoin: "round" } as const;

export const HomeIcon = () => (<svg className="fillable" {...base} aria-hidden="true"><path d="M3 10.5 12 3l9 7.5" /><path d="M5 9.5V21h14V9.5" /><path d="M10 21v-6h4v6" /></svg>);
export const SearchIcon = () => (<svg {...base} aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>);
export const CommunitiesIcon = () => (<svg className="fillable" {...base} aria-hidden="true"><circle cx="9" cy="8" r="3.2" /><path d="M3 20c0-3.3 2.7-6 6-6s6 2.7 6 6" /><circle cx="17" cy="9" r="2.6" /><path d="M16 14.2c2.9.4 5 2.8 5 5.8" /></svg>);
export const MessagesIcon = () => (<svg className="fillable" {...base} aria-hidden="true"><path d="M21 12a8 8 0 0 1-11.6 7.1L4 20.5l1.4-4.9A8 8 0 1 1 21 12Z" /></svg>);
export const ProfileIcon = () => (<svg {...base} aria-hidden="true"><circle cx="12" cy="8" r="4" /><path d="M4 21c0-4.4 3.6-8 8-8s8 3.6 8 8" /></svg>);
export const BellIcon = () => (<svg {...base} aria-hidden="true"><path d="M6 8a6 6 0 1 1 12 0c0 7 3 8 3 8H3s3-1 3-8" /><path d="M10 20a2 2 0 0 0 4 0" /></svg>);
export const GearIcon = () => (<svg {...base} aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z" /></svg>);

const small = { ...base, width: 17, height: 17 };
export const HeartIcon = () => (<svg {...small} aria-hidden="true"><path d="M12 20.5S3.5 15.6 3.5 9.4A4.7 4.7 0 0 1 12 6.7a4.7 4.7 0 0 1 8.5 2.7c0 6.2-8.5 11.1-8.5 11.1Z" /></svg>);
export const CommentIcon = () => (<svg {...small} aria-hidden="true"><path d="M21 12a8 8 0 0 1-11.6 7.1L4 20.5l1.4-4.9A8 8 0 1 1 21 12Z" /></svg>);
export const SendIcon = () => (<svg {...small} aria-hidden="true"><path d="M21 3 10 14" /><path d="M21 3l-6.5 18-4.5-7-7-4.5Z" /></svg>);
export const ReplayIcon = () => (<svg {...small} width={14} height={14} role="img" aria-label="Replay"><path d="M20 11a8 8 0 1 0-2 6" /><path d="M20 4v7h-7" /></svg>);
export const ReviewIcon = () => (<svg {...small} width={14} height={14} role="img" aria-label="Has a review"><path d="M4 6h16M4 12h16M4 18h10" /></svg>);
export const DotsIcon = () => (<svg {...small} width={20} height={20} aria-hidden="true" fill="currentColor" stroke="none"><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg>);

/** The logo: an M shaped like a game controller. The D-pad and the ring around the stick are see-through.
    Colours are --mark and --mark-stick in globals.css; app/icon.svg and app/apple-icon.png are the same drawing. */
export const Mark = () => {
  const id = useId();
  return (
    <svg viewBox="158 318 764 484" aria-hidden="true">
      <mask id={id} maskUnits="userSpaceOnUse" x="158" y="318" width="764" height="484">
        <rect x="158" y="318" width="764" height="484" fill="#fff" />
        <path d="M350 415 h48 v46 h46 v48 h-46 v46 h-48 v-46 h-46 v-48 h46 Z" fill="#000" stroke="#000" strokeWidth="10" strokeLinejoin="round" />
        <circle cx="706" cy="485" r="80" fill="#000" />
      </mask>
      <path mask={`url(#${id})`} d="M300 350 L420 350 L540 480 L660 350 L780 350 L890 770 L770 770 L690 610 L540 750 L390 610 L310 770 L190 770 Z" fill="var(--mark)" stroke="var(--mark)" strokeWidth="64" strokeLinejoin="round" />
      <circle cx="706" cy="485" r="48" fill="var(--mark-stick)" />
    </svg>
  );
};
