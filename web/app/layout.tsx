import type { Metadata, Viewport } from "next";
// Fonts are served by the site itself (no request to Google).
import "@fontsource/barlow/400.css";
import "@fontsource/barlow/500.css";
import "@fontsource/barlow/600.css";
import "@fontsource/barlow/700.css";
import "@fontsource/barlow-condensed/600.css";
import "@fontsource/barlow-condensed/700.css";
import "./globals.css";
import { AuthProvider } from "@/lib/auth";
import { ThemeProvider } from "@/lib/theme";

export const metadata: Metadata = {
  title: "Mains",
  description: "Your games, your ranks. Pick your Top 4, join communities, climb the ladders.",
  // On an iPhone home screen: our name, and a status bar that stays readable in both themes.
  appleWebApp: { capable: true, title: "Mains", statusBarStyle: "default" },
};

// "cover" lets the page use the whole screen; globals.css keeps content clear of the notch and home bar.
export const viewport: Viewport = { width: "device-width", initialScale: 1, viewportFit: "cover" };

// Runs before the page paints, so there's no flash of the wrong theme. Also keeps the browser's
// "you can install this" event for Settings > Install Mains: it can fire before React is ready.
const themeScript = `try{var t=localStorage.getItem("mains-theme")||"system";var d=t==="dark"||(t==="system"&&matchMedia("(prefers-color-scheme: dark)").matches);document.documentElement.dataset.theme=d?"dark":"light";var m=document.createElement("meta");m.name="theme-color";m.content=d?"#1d1b19":"#ffffff";document.head.appendChild(m);document.documentElement.dataset.skin=localStorage.getItem("mains-skin")||"default";document.documentElement.dataset.font=localStorage.getItem("mains-font")||"normal"}catch(e){}addEventListener("beforeinstallprompt",function(e){e.preventDefault();window.mainsInstall=e;dispatchEvent(new Event("mains-install"))})`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
      </head>
      <body>
        <ThemeProvider>
          <AuthProvider>{children}</AuthProvider>
        </ThemeProvider>
      </body>
    </html>
  );
}
