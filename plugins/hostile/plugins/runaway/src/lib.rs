//! Says back what it has heard. The page is what matters here.
use compguru_kit::{Answer, Question, Value, plugin};

plugin!(echo);

fn echo(q: &Question) -> Answer {
    Answer::data(Value::Object(q.body.clone()))
}
