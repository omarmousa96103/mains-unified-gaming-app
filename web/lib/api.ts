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
};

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
  top4: { position: number; title: string; slug: string; cover_url: string | null }[];
  followers_count: number;
  following_count: number;
  is_self: boolean;
  is_following: boolean;
  follows_you: boolean;
};
