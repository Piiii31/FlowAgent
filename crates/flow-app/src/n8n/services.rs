//! What n8n's service nodes are called, in words a person knows.

/// The end of an n8n node type, in lower case, and the name of the service.
const SERVICES: &[(&str, &str)] = &[
    ("gmail", "Gmail"),
    ("googlesheets", "Google Sheets"),
    ("googlecalendar", "Google Calendar"),
    ("googledrive", "Google Drive"),
    ("googledocs", "Google Docs"),
    ("googleslides", "Google Slides"),
    ("googletasks", "Google Tasks"),
    ("googlebigquery", "BigQuery"),
    ("googlecontacts", "Google Contacts"),
    ("slack", "Slack"),
    ("discord", "Discord"),
    ("telegram", "Telegram"),
    ("whatsapp", "WhatsApp"),
    ("microsoftoutlook", "Outlook"),
    ("microsoftteams", "Microsoft Teams"),
    ("microsoftexcel", "Excel"),
    ("microsoftonedrive", "OneDrive"),
    ("microsoftsql", "Microsoft SQL"),
    ("notion", "Notion"),
    ("airtable", "Airtable"),
    ("baserow", "Baserow"),
    ("nocodb", "NocoDB"),
    ("github", "GitHub"),
    ("gitlab", "GitLab"),
    ("jira", "Jira"),
    ("trello", "Trello"),
    ("asana", "Asana"),
    ("clickup", "ClickUp"),
    ("linear", "Linear"),
    ("todoist", "Todoist"),
    ("hubspot", "HubSpot"),
    ("salesforce", "Salesforce"),
    ("pipedrive", "Pipedrive"),
    ("zendesk", "Zendesk"),
    ("freshdesk", "Freshdesk"),
    ("intercom", "Intercom"),
    ("stripe", "Stripe"),
    ("shopify", "Shopify"),
    ("woocommerce", "WooCommerce"),
    ("paypal", "PayPal"),
    ("twilio", "Twilio"),
    ("sendgrid", "SendGrid"),
    ("mailchimp", "Mailchimp"),
    ("mailgun", "Mailgun"),
    ("typeform", "Typeform"),
    ("twitter", "X (Twitter)"),
    ("linkedin", "LinkedIn"),
    ("facebookgraphapi", "Facebook"),
    ("youtube", "YouTube"),
    ("reddit", "Reddit"),
    ("wordpress", "WordPress"),
    ("webflow", "Webflow"),
    ("supabase", "Supabase"),
    ("postgres", "Postgres"),
    ("mysql", "MySQL"),
    ("mongodb", "MongoDB"),
    ("redis", "Redis"),
    ("dropbox", "Dropbox"),
    ("box", "Box"),
    ("nextcloud", "Nextcloud"),
    ("ftp", "FTP"),
    ("emailsend", "Email (SMTP)"),
    ("emailreadimap", "Email (IMAP)"),
    ("rssfeedread", "RSS feed"),
    ("openai", "OpenAI"),
    ("awss3", "Amazon S3"),
    ("awsses", "Amazon SES"),
    ("spotify", "Spotify"),
    ("zoom", "Zoom"),
    ("calendly", "Calendly"),
    ("cal", "Cal.com"),
    ("mattermost", "Mattermost"),
    ("rocketchat", "Rocket.Chat"),
    ("wise", "Wise"),
    ("quickbooks", "QuickBooks"),
    ("xero", "Xero"),
    ("monday", "monday.com"),
    ("mondaycom", "monday.com"),
];

/// A node type's ending, such as `gmail` or `sendGrid`, as the service's name.
pub fn service_name(tail: &str) -> String {
    let key = tail.to_ascii_lowercase();
    SERVICES
        .iter()
        .find(|(known, _)| *known == key)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| humanise(tail))
}

/// `sendGrid` as `Send Grid`.
pub fn humanise(tail: &str) -> String {
    let mut out = String::new();
    for (i, c) in tail.chars().enumerate() {
        if c == '_' || c == '-' {
            out.push(' ');
        } else if c.is_ascii_uppercase() && i > 0 && !out.ends_with(' ') {
            out.push(' ');
            out.push(c);
        } else if i == 0 {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() {
        "Service".into()
    } else {
        out
    }
}

/// `getAll` as `get all`, and `databasePage` as `database page`.
pub fn words(camel: &str) -> String {
    let mut out = String::new();
    for c in camel.chars() {
        if c == '_' || c == '-' {
            out.push(' ');
        } else if c.is_ascii_uppercase() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_and_unknown_services() {
        assert_eq!(service_name("gmail"), "Gmail");
        assert_eq!(service_name("googleSheets"), "Google Sheets");
        assert_eq!(service_name("zohoCrm"), "Zoho Crm");
        assert_eq!(service_name(""), "Service");
    }

    #[test]
    fn camel_case_becomes_words() {
        assert_eq!(words("getAll"), "get all");
        assert_eq!(words("databasePage"), "database page");
        assert_eq!(words("post"), "post");
    }
}
