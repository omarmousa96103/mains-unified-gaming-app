// A tiny wrapper around fetch for talking to the Rust API.
// - Sends the session cookie on every request (credentials: "include").
// - Turns the API's error shape { error: { code, message } } into an ApiError you can catch.

export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8080/api/v1";

export class ApiError extends Error {
  constructor(public status: number, public code: string, message: string) {
    super(message);
  }
}

export async function api<T = unknown>(path: string, options: { method?: string; body?: unknown } = {}): Promise<T> {
  const res = await fetch(`${API_URL}${path}`, {
    method: options.method ?? "GET",
    credentials: "include",
    headers: options.body !== undefined ? { "Content-Type": "application/json" } : undefined,
    body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
  });

  if (res.status === 204) return undefined as T;

  const text = await res.text();
  const data = text ? safeJson(text) : undefined;
  if (!res.ok) {
    const err = (data as { error?: { code?: string; message?: string } } | undefined)?.error;
    throw new ApiError(res.status, err?.code ?? "HTTP_" + res.status, err?.message ?? text ?? "Request failed");
  }
  return data as T;
}

function safeJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

// ---- Types matching the API's JSON (see claude/api-design.md) ----

export type Me = {
  id: string;
  username: string;
  display_name: string;
  email: string;
  avatar_url: string | null;
  bio: string;
  pronouns: string | null;
  dm_privacy: "everyone" | "people_i_follow" | "friends";
  activity_visibility: "everyone" | "followers" | "friends" | "nobody";
  theme: "system" | "dark" | "light" | "custom";
  skin: "default" | "cobalt" | "jade";
  is_premium: boolean;
  moderates: boolean;
  notify_daily_rank: boolean;
  notify_friend_online: boolean;
  is_admin: boolean;
  is_minor: boolean;
  email_verified: boolean;
  onboarding_completed: boolean;
  created_at: string;
};

export type Game = {
  id: string;
  title: string;
  slug: string;
  cover_url: string | null;
  platforms: string[];
  release_year: number | null;
  total_rating: number | null;
};

export type GamePage = Game & {
  summary: string | null;
  storyline: string | null;
  genres: string[];
  platform_names: string[];
  release_date: string | null;
  user_rating: number | null;
  user_rating_count: number;
  critic_rating: number | null;
  critic_rating_count: number;
  total_rating_count: number;
  from_igdb: boolean;
  /** Set when the info comes from RAWG. */
  rawg_slug: string | null;
  community_id: string | null;
  member_count: number;
  is_member: boolean;
  my_role: string | null;
  developers: string[];
  publishers: string[];
  tags: string[];
  website: string | null;
  age_rating: string | null;
  playtime_hours: number | null;
  counts: { reviews: number; players: number; lists: number };
  /** The description, crew or cast is still being fetched: ask again with ?check=true. */
  filling: boolean;
  cast: Person[];
  crew: Person[];
};

/** role = the character they play, or their job. May be empty. */
export type Person = { name: string; role: string };

export type GamePlayers = {
  items: { username: string; display_name: string; avatar_url: string | null; rating: number | null; logged: boolean; minutes: number | null; i_follow: boolean }[];
  total: number;
  shown: number;
};

export type SuggestedPlayer = { username: string; display_name: string; avatar_url: string | null; mains: string[]; communities: number };
export type Suggestions = {
  communities: { slug: string; title: string; cover_url: string | null; member_count: number }[];
  players: SuggestedPlayer[];
};

export type Head2HeadRound = {
  key: "hours" | "month_hours" | "trophies" | "progress" | "games" | "finished" | "reviews" | "times_finished";
  /** null: no linked account, so we don't know. */
  mine: number | null;
  theirs: number | null;
  winner: "me" | "them" | "tie" | null;
};
export type Head2Head = {
  me: { username: string; display_name: string; avatar_url: string | null };
  them: { username: string; display_name: string; avatar_url: string | null };
  game: { slug: string; title: string; cover_url: string | null } | null;
  rounds: Head2HeadRound[];
  score: { me: number; them: number };
  shared: { slug: string; title: string; cover_url: string | null; my_minutes: number | null; their_minutes: number | null }[];
};

export type GameList = {
  id: string;
  author: Author;
  title: string;
  description: string;
  ranked: boolean;
  private: boolean;
  like_count: number;
  liked_by_me: boolean;
  mine: boolean;
  game_count: number;
  preview: { title: string; slug: string; cover_url: string | null }[];
  updated_at: string;
};
export type GameListPage = GameList & { games: Game[] };
export type MyList = { id: string; title: string; private: boolean; has_game: boolean };

export type Author = { username: string; display_name: string; avatar_url: string | null };

export type CommunityPage = {
  slug: string;
  title: string;
  cover_url: string | null;
  about: string;
  member_count: number;
  in_chat: number;
  moderators: Author[];
  is_member: boolean;
  my_role: string | null;
  can_moderate: boolean;
  application_pending: boolean;
  banned: boolean;
};

export type Post = {
  id: string;
  author: Author;
  community: { slug: string; title: string } | null;
  body: string;
  like_count: number;
  comment_count: number;
  liked_by_me: boolean;
  can_delete: boolean;
  media: string[];
  created_at: string;
};

export type Comment = { id: string; author: Author; parent_id: string | null; body: string; created_at: string; can_delete: boolean };

export type ChatMessage = { id: string; community_slug: string; sender: Author; body: string; created_at: string; deleted?: boolean };

export type Page<T> = { items: T[]; next_cursor: string | null };

export type LadderEntry = { rank: number; username: string; display_name: string; avatar_url: string | null; value: number };

export type Ladder = {
  game_title: string;
  game_slug: string;
  platforms: string[];
  platform: string;
  period: "month" | "all";
  metric: "hours" | "trophies";
  season_ends_at: string | null;
  entries: LadderEntry[];
  me: LadderEntry | null;
};

export type Link = {
  id: string;
  platform: "steam" | "psn" | "xbox";
  gamertag: string | null;
  avatar_url: string | null;
  show_publicly: boolean;
  last_sync_error: string | null;
  last_synced_at: string | null;
  link_method: string;
  relink_soon: boolean;
};

export type LinkOptions = { psn_signin: boolean; psn_code: boolean; xbox: boolean; cs2: boolean; fortnite: boolean; apex: boolean };
export type Competitive = {
  game: "fortnite" | "apex" | "cs2";
  handle: string;
  verified: boolean;
  stats: Record<string, string | number | null>;
  last_synced_at: string | null;
  last_sync_error: string | null;
};

/** WebSocket address for live chat (same server as the API). */
export function wsUrl(path: string) {
  return API_URL.replace(/^http/, "ws") + path;
}

export function platformName(p: string) {
  return p === "psn" ? "PlayStation" : p === "xbox" ? "Xbox" : p === "steam" ? "PC" : p;
}

/** "3 h ago", "just now", "Dec 2" */
/** Adds messages to a list: no doubles, oldest first. What you just sent, the history and live
 *  messages come from separate requests, so they can arrive in any order. */
export function mergeMessages<T extends { id: string; created_at: string }>(have: T[], more: T[]): T[] {
  const byId = new Map([...have, ...more].map((m) => [m.id, m]));
  return [...byId.values()].sort((a, b) => Date.parse(a.created_at) - Date.parse(b.created_at));
}

export function timeAgo(iso: string) {
  const s = (Date.now() - new Date(iso).getTime()) / 1000;
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  if (s < 7 * 86400) return `${Math.floor(s / 86400)} d ago`;
  return new Date(iso).toLocaleDateString("en", { month: "short", day: "numeric" });
}

export type TopGame = { position: number; game_id: string; title: string; slug: string; cover_url: string | null };

export type MyCommunity = {
  community_id: string;
  game_title: string;
  game_slug: string;
  cover_url: string | null;
  member_count: number;
  role: string;
  source: "top4" | "manual";
};

export type Profile = {
  id: string;
  username: string;
  display_name: string;
  avatar_url: string | null;
  bio: string;
  pronouns: string | null;
  gender: string | null;
  member_since: string;
  roles: { admin: boolean; moderator_of: string[]; premium: boolean; verified: boolean };
  skin: "default" | "cobalt" | "jade";
  badges: Badge[];
  top4: { position: number; title: string; slug: string; cover_url: string | null; poster_url: string | null }[];
  banner_url: string | null;
  linked: { platform: string; gamertag: string | null }[];
  followers_count: number;
  following_count: number;
  is_self: boolean;
  is_following: boolean;
  follows_you: boolean;
  blocked_by_me: boolean;
  online: { platform: string; game_name: string | null; since: string | null; slug: string | null; cover_url: string | null } | null;
  picked_roles: Role[];
  /** Only present for the player themself and the admin. */
  under_18?: boolean;
  mutual: { title: string; slug: string; cover_url: string | null; moderator: boolean }[];
  community: { title: string; joined_at: string } | null;
};

export type Role = { id: string; label: string };
export type MyRoles = { groups: { id: string; title: string; max: number; options: Role[] }[]; picked: Role[] };

/** "35 min", "2 h 5 min" */
export function playedFor(since: string) {
  const m = Math.max(1, Math.floor((Date.now() - new Date(since).getTime()) / 60000));
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ""}`;
}

export type Notification = {
  id: string;
  kind:
    | "follow" | "post_like" | "comment" | "message" | "friend_online" | "daily_rank" | "badge_won"
    | "mod_approved" | "mod_rejected" | "content_removed" | "community_ban" | "review_like" | "list_like" | "mod_removed";
  actor: Author | null;
  post_id: string | null;
  post_snippet: string | null;
  data: Record<string, string | number>;
  read: boolean;
  created_at: string;
};

export type Unread = { notifications: number; messages: number };

export type Conversation = {
  id: string;
  with: Author;
  last_message: string | null;
  last_message_at: string;
  unread: boolean;
};

export type DirectMessage = {
  id: string;
  mine: boolean;
  sender: Author;
  body: string;
  shared: { gone: true } | { gone?: undefined; id: string; author: string; body: string; community: string | null; media: string | null } | null;
  created_at: string;
};

export type ReportView = {
  id: string;
  target_type: "post" | "comment" | "chat_message" | "user";
  target_id: string;
  reason: string;
  details: string | null;
  status: string;
  action: string | null;
  reporter: Author;
  reported: Author | null;
  game_slug: string | null;
  game_title: string | null;
  content: string | null;
  content_removed: boolean;
  same_target_reports: number;
  created_at: string;
};

export type ApplicationReview = {
  id: string;
  applicant: Author;
  member_since: string;
  game_slug: string;
  game_title: string;
  cover_letter: string;
  status: string;
  created_at: string;
  posts_in_community: number;
  chat_messages_in_community: number;
  reports_against: number;
  upheld_reports_against: number;
  past_community_bans: number;
  recent: { kind: "post" | "chat"; body: string; created_at: string; removed: boolean }[];
};

export type ModeratedCommunity = { game_slug: string; game_title: string; open_reports: number };
export type BanView = { user: Author; reason: string | null; until: string | null; created_at: string };

export type Badge = { game_slug: string; game_title: string; platform: string; place: 1 | 2 | 3; season: string; minutes: number };

/** "2026-11" -> "Nov 2026" */
export function seasonName(season: string) {
  const [y, m] = season.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, 1)).toLocaleDateString("en", { month: "short", year: "numeric", timeZone: "UTC" });
}

export type GameRef = { slug: string; title: string; cover_url: string | null };
export type Activity = {
  sessions: { player: Author; game: GameRef; platform: string; minutes: number; ended_at: string }[];
  weekly_players: { player: Author; game: GameRef; minutes: number }[];
  top_game: { game: GameRef; minutes: number; players: number } | null;
  completions: { player: Author; game: GameRef; platform: string; trophies: number; at: string }[];
};

/** 95 -> "1 h 35 min", 40 -> "40 min" */
export function duration(minutes: number) {
  const h = Math.floor(minutes / 60);
  const m = Math.round(minutes % 60);
  if (h === 0) return `${m} min`;
  return m ? `${h} h ${m} min` : `${h} h`;
}

// Where someone is online. Ladders call Steam "PC", but here the service itself is meant.
export const onlineOn = (p: string) => (p === "steam" ? "Steam" : platformName(p));

export const isVideo = (url: string) => url.endsWith(".mp4");

export type Uploaded = { id: string; url: string; width: number; height: number };

/** Uploads a picture. purpose: avatar | banner | post | poster */
export async function uploadPicture(file: File, purpose: "avatar" | "banner" | "post" | "poster" | "clip"): Promise<Uploaded> {
  const clip = purpose === "clip";
  if (file.size > (clip ? 60 : 10) * 1024 * 1024) throw new ApiError(400, "TOO_BIG", clip ? "Clips can be up to 60 MB" : "Pictures can be up to 10 MB");
  const form = new FormData();
  form.append("purpose", purpose);
  form.append("file", file);
  const res = await fetch(`${API_URL}/uploads`, { method: "POST", credentials: "include", body: form });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new ApiError(res.status, data?.error?.code ?? "UPLOAD_FAILED", data?.error?.message ?? "Upload failed");
  return data as Uploaded;
}

export type GameLog = {
  id: string;
  author: Author;
  game: GameRef;
  playthrough: "first" | "replay";
  status: "completed" | "dropped";
  platform: string | null;
  rating: number | null; // 1-10 = half stars
  review: string | null;
  spoilers: boolean;
  finished_on: string; // YYYY-MM-DD
  like_count: number;
  liked_by_me: boolean;
  mine: boolean;
  verified_minutes: number | null;
  created_at: string;
};

export type ReviewsPage = {
  items: GameLog[];
  next_cursor: string | null;
  histogram: number[];
  average: number | null;
  ratings: number;
  logs: number;
  my_logs: GameLog[];
};

export type Diary = { items: GameLog[]; next_cursor: string | null; total: number; this_year: number };

export const LOG_PLATFORMS: [string, string][] = [
  ["psn", "PlayStation"],
  ["xbox", "Xbox"],
  ["steam", "PC"],
  ["switch", "Switch"],
  ["mobile", "Mobile"],
  ["other", "Other"],
];
