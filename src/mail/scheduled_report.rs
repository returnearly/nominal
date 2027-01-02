use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};

use crate::reports::UptimeReportSummary;

pub struct ScheduledReportMail {
    pub report_name: String,
    pub summary: UptimeReportSummary,
}

impl Mailable for ScheduledReportMail {
    fn build(&self) -> laravel::Result<Message> {
        let name = &self.report_name;
        let summary = self.summary.view_data();

        Ok(Message::new()
            .subject(format!("{name}: {}", summary.period))
            .view(view("mail.scheduled-report", data! { name, summary })))
    }
}
