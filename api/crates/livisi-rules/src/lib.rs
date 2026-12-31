//! Lets the home react to what the controller does not know: the weather, the price of power, a
//! calendar, a call of another program. The controller's own scenarios stay with the controller.

mod application;
mod domain;

pub use application::{Hands, Kept, Outside, RuleError, RuleState, RulesService, RulesStore};
pub use domain::{
    Action, CalendarEvent, Facts, Price, Rule, Sources, Trigger, Weather, WeatherValue,
};
