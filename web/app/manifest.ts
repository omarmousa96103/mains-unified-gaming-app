import type { MetadataRoute } from "next";

// Makes the site installable: added to a home screen, it opens full screen with our icon.
export default function manifest(): MetadataRoute.Manifest {
  return {
    id: "/",
    name: "Mains",
    short_name: "Mains",
    description: "Your games, your ranks. Pick your Top 4, join communities, climb the ladders.",
    start_url: "/home",
    scope: "/",
    display: "standalone",
    background_color: "#1d1b19",
    theme_color: "#1d1b19",
    categories: ["games", "social"],
    icons: [
      { src: "/icons/192.png", sizes: "192x192", type: "image/png" },
      { src: "/icons/512.png", sizes: "512x512", type: "image/png" },
      // Android cuts this one into its own shape, so the logo sits well inside the edges.
      { src: "/icons/maskable-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
    ],
  };
}
