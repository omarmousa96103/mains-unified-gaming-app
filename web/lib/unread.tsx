"use client";

// Unread counts for the menu badges. Checks every 20 seconds and whenever the tab comes back into view.

import { createContext, useCallback, useContext, useEffect, useState } from "react";
import { api, type Unread } from "@/lib/api";

const Ctx = createContext<{ unread: Unread; refresh: () => void }>({
  unread: { notifications: 0, messages: 0 },
  refresh: () => {},
});

export function UnreadProvider({ children }: { children: React.ReactNode }) {
  const [unread, setUnread] = useState<Unread>({ notifications: 0, messages: 0 });
  const refresh = useCallback(() => {
    api<Unread>("/me/unread").then(setUnread).catch(() => {});
  }, []);
  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 20_000);
    const onVis = () => document.visibilityState === "visible" && refresh();
    document.addEventListener("visibilitychange", onVis);
    return () => {
      clearInterval(t);
      document.removeEventListener("visibilitychange", onVis);
    };
  }, [refresh]);
  return <Ctx.Provider value={{ unread, refresh }}>{children}</Ctx.Provider>;
}

export const useUnread = () => useContext(Ctx);
