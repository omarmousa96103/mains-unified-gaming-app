import LegalPage from "@/components/LegalPage";

export const metadata = { title: "Privacy policy · Mains" };

export default function Privacy() {
  return (
    <LegalPage title="Privacy policy" updated="25 December 2026">
      <p>
        Mains is a social network for gamers. This page explains, in plain words, what we collect, why, who can see it, and
        what you can do about it. Mains is run by [legal name / company], [address]. Contact: [privacy@your-domain].
      </p>

      <h2>The short version</h2>
      <ul>
        <li>We don&apos;t sell your data and we don&apos;t show ads.</li>
        <li>Your date of birth and email are never shown to other players.</li>
        <li>We don&apos;t read your direct messages.</li>
        <li>Linked platform stats are read-only and you can disconnect at any time, which deletes them.</li>
        <li>You can delete your account in Settings. Everything is erased after 30 days.</li>
      </ul>

      <h2>What we collect</h2>
      <table>
        <thead>
          <tr><th>What</th><th>Why</th></tr>
        </thead>
        <tbody>
          <tr><td>Email, username, display name, password (stored only as a secure hash)</td><td>To create and secure your account, and to send account emails (confirm email, reset password).</td></tr>
          <tr><td>Date of birth</td><td>To check you&apos;re at least 13 and to turn on extra protections for players under 18. Never shown to other players. If you choose the 18+ role, we check it against this date.</td></tr>
          <tr><td>Profile: bio, pronouns, gender (optional), pictures, Top 4, badges</td><td>To show your profile. You choose what to fill in.</td></tr>
          <tr><td>Posts, comments, community chat messages, game logs and reviews, likes, follows</td><td>That&apos;s the service: sharing with other players.</td></tr>
          <tr><td>Direct messages</td><td>So you and the other person can read them. We don&apos;t read them; see &quot;Direct messages&quot; below.</td></tr>
          <tr><td>Linked accounts (Steam, PlayStation, Xbox): account ID, gamertag, avatar, playtime, trophies/achievements</td><td>To show verified stats and run ladders. Only if you link an account.</td></tr>
          <tr><td>PlayStation access tokens</td><td>To keep syncing your stats. Stored encrypted, deleted when you disconnect.</td></tr>
          <tr><td>Competitive game names and stats (FACEIT, Fortnite, Apex)</td><td>To show your stats on your profile. Only if you add them.</td></tr>
          <tr><td>Reports you send and moderation actions</td><td>To keep communities safe and review decisions.</td></tr>
          <tr><td>A login cookie and recent failed log-in attempts (by email)</td><td>To keep you signed in and stop password guessing.</td></tr>
        </tbody>
      </table>
      <p>
        Pictures you upload are re-saved by our server, which removes hidden information such as the GPS location phones add to
        photos. Video clips are converted the same way. We don&apos;t use advertising or tracking cookies.
      </p>

      <h2>Who can see what</h2>
      <ul>
        <li><strong>Everyone:</strong> your username, display name, profile picture and banner, bio, the roles you pick, Top 4, badges, joined date, public posts, reviews and diary.</li>
        <li><strong>Only if you choose:</strong> your gamertags (off by default), gender, and your gaming activity, including whether you&apos;re online on a linked platform and what you&apos;re playing (everyone, followers, friends or nobody).</li>
        <li><strong>Never:</strong> your email, date of birth, password, or platform tokens.</li>
        <li><strong>Moderators</strong> see reports about their community and the reported content. When someone applies to moderate, the admin reviews their public posts and chat only.</li>
      </ul>

      <h2>Direct messages</h2>
      <p>
        We don&apos;t read your messages, and they&apos;re never part of moderator reviews. We would only access them if the law
        requires it or to protect someone from serious harm.
      </p>

      <h2>Players under 18</h2>
      <p>
        You must be at least 13 to use Mains [check: 16 in some EU countries without parental consent]. Other players are never told that
        someone is under 18; only the player and the admin can see it. For players under 18,
        direct messages and gaming activity are limited to friends (people who follow each other) and can&apos;t be opened up,
        and they can&apos;t become moderators.
      </p>

      <h2>Services we use</h2>
      <p>These companies process data for us to run Mains. They may only use it to provide their service:</p>
      <ul>
        <li>Oracle Cloud (servers), Neon (database), Vercel (website), Cloudflare R2 (pictures), Resend (emails).</li>
        <li>When you link or add an account, we fetch your data from that platform at your request: Valve (Steam), Sony (PlayStation), Microsoft through OpenXBL (Xbox), FACEIT, fortnite-api.com, apexlegendsapi.com.</li>
        <li>Game information and pictures come from RAWG. Your browser loads the pictures from RAWG&apos;s servers, which see your IP address like any website does. We send them no other personal data. Voice cast comes from Wikidata; no personal data is sent to them.</li>
      </ul>
      <p>Mains isn&apos;t affiliated with or endorsed by Sony, Microsoft, Valve, Epic, EA, Riot or FACEIT.</p>

      <h2>How long we keep things</h2>
      <ul>
        <li>Your account and content: until you delete your account, then 30 days (logging back in cancels the deletion).</li>
        <li>Linked platform stats and tokens: until you disconnect that platform.</li>
        <li>Notifications: 90 days. Failed log-in records: 1 day. Unused uploaded pictures: 1 day.</li>
        <li>Moderation records: [period], so repeated abuse can be recognized.</li>
      </ul>

      <h2>Your rights</h2>
      <p>
        You can see and edit most of your data in Settings, and delete your account there. You can also ask us for a copy of
        your data, to correct it, or to delete it by writing to [privacy@your-domain]. If you&apos;re in the EU or UK you can
        complain to your data protection authority. [Lawyer: add legal bases (contract, legitimate interest, consent) and the
        controller&apos;s details.]
      </p>

      <h2>Security</h2>
      <p>
        Passwords are hashed with Argon2, platform tokens are encrypted with a key kept separate from the database, and all
        connections use HTTPS. No system is perfectly secure; if something goes wrong that affects you, we&apos;ll tell you.
      </p>

      <h2>Changes</h2>
      <p>If we change this policy in a way that matters, we&apos;ll tell you in the app before it applies.</p>
    </LegalPage>
  );
}
