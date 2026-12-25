"use client";

// One post on its own page: opened from a notification or a shared message.

import { useParams, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import PostCard from "@/components/PostCard";
import { api, type Post } from "@/lib/api";

export default function PostPage() {
  return (
    <AppShell>
      <OnePost />
    </AppShell>
  );
}

function OnePost() {
  const { id } = useParams<{ id: string }>();
  const router = useRouter();
  const [post, setPost] = useState<Post | null | "gone">(null);
  useEffect(() => {
    api<Post>(`/posts/${id}`).then(setPost).catch(() => setPost("gone"));
  }, [id]);
  return (
    <div className="narrow">
      {post === null && <p className="muted">Loading…</p>}
      {post === "gone" && <p className="muted">This post was deleted, or only some people can see it.</p>}
      {post && post !== "gone" && <PostCard post={post} startOpen onDeleted={() => router.push("/home")} />}
    </div>
  );
}
