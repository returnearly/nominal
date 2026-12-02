use laravel::auth::Authenticated;
use laravel::broadcast::Channels;

use crate::models::User;

pub fn routes(channel: &mut Channels) {
    channel.private("monitors", async |_user: Authenticated<User>| true);
    channel.private("monitors.{monitor}", async |_user: Authenticated<User>| true);
}
