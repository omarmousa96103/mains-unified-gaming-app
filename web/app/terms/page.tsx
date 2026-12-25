import LegalPage from "@/components/LegalPage";

export const metadata = { title: "Terms of service · Mains" };

export default function Terms() {
  return (
    <LegalPage title="Terms of service" updated="25 December 2026">
      <p>
        These terms are the agreement between you and [legal name / company] (&quot;Mains&quot;, &quot;we&quot;) for using the
        Mains website and apps. By creating an account you agree to them.
      </p>

      <h2>1. Who can use Mains</h2>
      <p>
        You must be at least 13 [or the minimum age where you live]. Give your real date of birth: it&apos;s private and used
        to protect younger players. One person, one account.
      </p>

      <h2>2. Your account</h2>
      <p>
        Keep your password safe; you&apos;re responsible for what happens on your account. Usernames that impersonate others or
        are offensive may be changed or removed.
      </p>

      <h2>3. Your content</h2>
      <p>
        You own what you post (posts, reviews, pictures, messages). You give Mains permission to store and show it on Mains so
        the service works, for as long as it&apos;s on Mains. Only post things you have the right to share.
      </p>

      <h2>4. Community rules</h2>
      <p>Don&apos;t:</p>
      <ul>
        <li>Harass, bully, threaten or dox anyone, or post hate speech.</li>
        <li>Post sexual content, and never anything sexual involving minors (we report it to the authorities).</li>
        <li>Spam, scam, sell accounts, boosting or in-game currency.</li>
        <li>Cheat the ladders or share cheats; impersonate other people.</li>
        <li>Post spoilers in a review without marking it as containing spoilers.</li>
        <li>Try to break, overload or scrape Mains, or get into other people&apos;s accounts.</li>
      </ul>

      <h2>5. Moderation</h2>
      <p>
        Community moderators and the Mains admin can remove content and ban players from a community or from Mains for breaking
        these rules. Serious or repeated abuse can lead to a permanent ban. If you think a decision was wrong, write to
        [support@your-domain].
      </p>

      <h2>6. Linked accounts and ladders</h2>
      <p>
        Linking Steam, PlayStation or Xbox lets us read your stats; Mains is not affiliated with Sony, Microsoft or Valve, and
        some links rely on unofficial methods those companies could change or stop. Ladders use verified data only. Playtime
        that looks impossible doesn&apos;t count, and we may remove badges won by cheating.
      </p>

      <h2>7. Premium</h2>
      <p>
        During the beta everything is free. When Premium launches (planned at $3/month or $30/year), the price, renewal and how
        to cancel will be shown before you pay. Community moderators get Premium free while they moderate. [Lawyer: refund and
        consumer-law wording per country.]
      </p>

      <h2>8. Ending your account</h2>
      <p>
        You can delete your account at any time in Settings. We may suspend or close accounts that break these terms or the law.
      </p>

      <h2>9. No guarantees</h2>
      <p>
        Mains is provided &quot;as is&quot;, especially during the beta: features may change, and the service may sometimes be
        unavailable. To the extent the law allows, Mains isn&apos;t liable for indirect losses, and our total liability is
        limited to [amount / what you paid in the last 12 months].
      </p>

      <h2>10. Changes and law</h2>
      <p>
        We&apos;ll tell you before important changes to these terms apply. These terms are governed by the laws of [country],
        without taking away rights you have under the laws where you live. Questions: [support@your-domain].
      </p>
    </LegalPage>
  );
}
