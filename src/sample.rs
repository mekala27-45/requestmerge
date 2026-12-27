//! Planted sample export. Five duplicate clusters, one opposing
//! request that must not merge into its positive twin, and two
//! singletons. Account revenue repeats inside the dark mode cluster
//! on purpose so the dedupe rule is visible in the demo numbers.

pub const SAMPLE_CSV: &str = "\
id,title,body,votes,account,segment,revenue,status,created
R01,Dark mode for the dashboard,Working late is painful with the bright dashboard. A dark theme would help the whole support team.,42,Acme Health,enterprise,4200,planned,2026-09-14
R02,Add a dark theme,Night shifts need a dark mode in the dashboard to cut eye strain.,35,Acme Health,enterprise,4200,open,2026-10-02
R03,Night mode please,The dashboard is blinding at night. Please add dark mode with a toggle.,18,Brightline,mid-market,900,open,2026-10-19
R04,Dark mode toggle in settings,\"A dark theme toggle in settings for the dashboard, saved per user.\",9,Northwind,smb,240,open,2026-11-05
R05,Export reports to CSV,Finance needs to export report data to CSV for month end close.,51,Acme Health,enterprise,4200,in progress,2026-08-30
R06,Download data as spreadsheet,Let us download report data as a CSV spreadsheet instead of copying tables by hand.,27,Globex,enterprise,3100,open,2026-09-22
R07,CSV export for audit,Export to CSV with filters applied so audit can check the numbers.,12,Initech,mid-market,1100,shipped,2026-10-11
R08,SSO with SAML,Enterprise security requires SSO through SAML before renewal. Contact dana@acme-health.example for the review.,64,Acme Health,enterprise,4200,planned,2026-07-18
R09,Single sign on for enterprise,Add SAML single sign on so IT can enforce login policy.,38,Globex,enterprise,3100,open,2026-08-25
R10,Login through our identity provider,SSO login with SAML and SCIM provisioning for new hires.,21,Umbrella,enterprise,5600,open,2026-09-09
R11,Offline mode for mobile app,Field reps lose signal on site. The mobile app needs offline mode with sync when back online.,47,Brightline,mid-market,900,planned,2026-09-03
R12,Mobile app offline sync,Offline access on mobile with automatic sync of notes and photos.,29,Northwind,smb,240,open,2026-10-07
R13,Work offline on phone,Phone app should work offline and sync changes later.,15,Hooli,mid-market,1500,open,2026-11-12
R14,Slack alerts for failures,Send Slack notifications when a sync fails so on call sees it fast.,33,Initech,mid-market,1100,open,2026-10-21
R15,Notifications in Slack,Slack alerts for failed jobs and weekly digest notifications.,19,Hooli,mid-market,1500,open,2026-11-01
R16,Remove dark mode,Dark mode hurts readability for our team. Remove the dark theme option entirely.,6,Umbrella,enterprise,5600,open,2026-11-20
R17,Higher API rate limits,Raise API rate limits for bulk imports during migration weekends.,14,Globex,enterprise,3100,open,2026-10-15
R18,Audit log for admin actions,An audit log of admin actions with export for compliance reviews.,25,Umbrella,enterprise,5600,declined,2026-08-12
";

pub const SAMPLE_JSON: &str = r#"{
  "requests": [
    {"id": "J01", "title": "Dark mode", "body": "Dark theme for the dashboard at night", "votes": 10, "account": "Acme", "segment": "enterprise", "revenue": 1000, "status": "open", "created": "2026-10-01"},
    {"id": "J02", "title": "Night theme", "body": "Dashboard dark mode toggle", "votes": 5, "account": "Beta", "segment": "smb", "revenue": 200, "status": "open", "created": "2026-10-03"},
    {"id": "J03", "title": "CSV export", "body": "Export reports to CSV", "votes": 8, "account": "Acme", "segment": "enterprise", "revenue": 1000, "status": "planned", "created": "2026-10-05"}
  ]
}
"#;
