use super::style::*;
pub const JOBS: [(&str, &str, &str, usize, Tone); 4] = [
    ("Graphic Designer", "Bacolod City", "Hybrid", 16, PURPLE),
    ("Sales Associate", "Iloilo City", "On-site", 14, BLUE),
    ("Admin Assistant", "Bacolod City", "On-site", 11, TEAL),
    ("Content Writer", "Cebu City", "Remote", 7, GOLD),
];
pub struct Person {
    pub name: &'static str,
    pub job: usize,
}
const fn person(name: &'static str, job: usize) -> Person {
    Person { name, job }
}
pub const PEOPLE: [Person; 10] = [
    person("Mika Reyes", 0),
    person("Joaquin Sy", 1),
    person("Andrea Tan", 2),
    person("Carlo Mendoza", 3),
    person("Lara Dizon", 0),
    person("Gio Perez", 1),
    person("Nina Cruz", 2),
    person("Bea Mercado", 3),
    person("Jules Lopez", 1),
    person("Rina Santos", 2),
];
