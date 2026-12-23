use std::sync::Arc;

use super::*;
use crate::script::Variables;

/// Runs a script with variables that others may share.
fn share(source: &str, variables: &Arc<Variables>) -> Vec<String> {
    let fake = Fake::default();
    let outcome = run(source, &CancellationToken::new(), &fake, variables);
    assert_eq!(outcome, Outcome::Finished, "{source}");
    fake.log.take()
}

/// Runs a script in which one player writes these lines.
fn chat(source: &str, lines: &[&str]) -> Vec<String> {
    let fake = Fake::default();
    *fake.events.borrow_mut() = (lines.iter())
        .map(|line| GameEvent::Chat {
            sender: "Steve".into(),
            message: (*line).into(),
        })
        .collect();
    play_with(source, &fake)
}

fn all_show(cases: &[(&str, &str)]) {
    for (expr, expected) in cases {
        assert_eq!(show(expr), *expected, "{expr}");
    }
}

/// Runs lines and checks what they print, joined with commas.
fn all_play(cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        assert_eq!(play(source).join(", "), *expected, "{source}");
    }
}

#[test]
fn global_variables_are_shared_and_kept() {
    let shared = Arc::default();
    let first = "set {Home} to \"base\"\nset {_x} to 1\nset {-y} to 2\nadd 5 to {n::*}";
    assert!(share(first, &shared).is_empty());
    let log = share("print \"%{home}% %{_x}% %{-y}% %{n::1}%\"", &shared);
    assert_eq!(log, ["base <none> 2 5"]);
}

#[test]
fn bots_do_not_lose_each_others_changes() {
    let shared: Arc<Variables> = Arc::default();
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let shared = shared.clone();
            thread::spawn(move || {
                let source = "loop 300 times:\n\tadd 1 to {x}\n\tadd loop-value to {all::*}\n\
                              \tremove 1 from {y}";
                share(source, &shared)
            })
        })
        .collect();
    for thread in threads {
        assert!(thread.join().unwrap().is_empty());
    }
    let log = share("print \"%{x}% %size of {all::*}% %{y}%\"", &shared);
    assert_eq!(log, ["1200 1200 -1200"]);
}

#[test]
fn defaults_only_fill_what_is_missing() {
    let shared = Arc::default();
    let source = "variables:\n\t{count} = 5\n\t{money::%player%} = 100\n\nadd 1 to {count}\n\
                  set {_p} to \"steve\"\nadd 1 to {money::%{_p}%}\n\
                  print \"%{count}% %{money::%{_p}%}% %{money::%\"alex\"%}% %{money::*}%\"";
    assert_eq!(share(source, &shared), ["6 101 100 101"]);
    assert_eq!(share(source, &shared), ["7 102 100 102"]);
}

#[test]
fn lists_work_like_in_skript() {
    all_play(&[
        (
            "set {a::*} to 3, 1 and 2\ndelete {a::2}\nadd 9 to {a::*}\nprint {a::*}\nprint indices of {a::*}",
            "3, 9 and 2, 1, 2 and 3",
        ),
        (
            "set {a} to 1\nset {a::*} to 2 and 3\ndelete {a}\nprint size of {a::*}\nset {a} to 5\ndelete {a::*}\nprint {a}",
            "2, 5",
        ),
        (
            "set {_a::x::1} to 1\nset {_a::x::2} to 2\nset {_a::y} to 3\nprint {_a::*}\nprint {_a::x::*}\nprint recursive size of {_a::*}",
            "3, 1 and 2, 3",
        ),
        (
            "set {_a::b} to 1\nset {_a::a} to 2\nset {_b::*} to {_a::*}\nprint indices of {_b::*}\nset {_b::*} to keyed {_a::*}\nprint indices of {_b::*}",
            "1 and 2, a and b",
        ),
        (
            "set {_a::10} to 1\nset {_a::9} to 2\nset {_a::x} to 3\nloop {_a::*}:\n\tprint \"%loop-index% %loop-value%\"",
            "9 2, 10 1, x 3",
        ),
        // A loop goes over what was there when it began.
        (
            "set {_a::*} to 1, 2 and 3\nloop {_a::*}:\n\tadd 1 to {_a::*}\n\tdelete {_a::3}\n\tprint loop-value",
            "1, 2, 3",
        ),
        (
            "set {_a::*} to 1, 2, 1 and 1\nremove 1 from {_a::*}\nprint {_a::*}\nremove all 1 from {_a::*}\nprint {_a::*}",
            "2, 1 and 1, 2",
        ),
        (
            "set {_a::*} to 3, 1 and 2\nsort {_a::*}\nprint {_a::*}\nsort {_a::*} in descending order\nprint {_a::*}",
            "1, 2 and 3, 3, 2 and 1",
        ),
        (
            "set {_a::*} to \"ccc\", \"a\" and \"bb\"\nsort {_a::*} by character count of input\nprint {_a::*}\nmap {_a::*} using \"%input%!\"\nprint {_a::*}",
            "a, bb and ccc, a!, bb! and ccc!",
        ),
        (
            "set {_a::*} to 1, 2 and 3\nset {_b} to 1\ndelete {_a::*}, {_b}\nprint \"%{_a::*}% %{_b}%\"",
            "<none> <none>",
        ),
    ]);
}

#[test]
fn functions_take_and_return_lists() {
    let source = "function total(numbers: numbers, extra: number = 10) :: number:\n\
        \tset {_sum} to {_extra}\n\tloop {_numbers::*}:\n\t\tadd loop-value to {_sum}\n\treturn {_sum}\n\n\
        function first(items: texts) returns text:\n\treturn first element of {_items::*}\n\n\
        set {_n::*} to 1, 2 and 3\nprint total({_n::*})\nprint total({_n::*}, 0)\n\
        print first(\"a\", \"b\")\nprint total(\"x\")";
    assert_eq!(
        play(source),
        [
            "16",
            "6",
            "a",
            "Line 14: total needs a number for numbers, not x"
        ]
    );
}

#[test]
fn list_expressions() {
    all_show(&[
        ("sorted 3, 1 and 2", "1, 2 and 3"),
        ("sorted (\"b\", \"C\" and \"a\")", "a, b and C"),
        ("reversed (1, 2 and 3)", "3, 2 and 1"),
        ("size of shuffled (1, 2 and 3)", "3"),
        ("first element of (4, 5 and 6)", "4"),
        ("last element of (4, 5 and 6)", "6"),
        ("2nd element of (4, 5 and 6)", "5"),
        ("2nd last element of (4, 5 and 6)", "5"),
        ("9th element of (4, 5 and 6)", "<none>"),
        ("first 2 elements of (4, 5 and 6)", "4 and 5"),
        ("last 2 elements of (4, 5 and 6)", "5 and 6"),
        ("elements from 2 to 3 of (4, 5 and 6)", "5 and 6"),
        ("size of 2 random elements of (4, 5 and 6)", "2"),
        (
            "sorted 3 random distinct elements of (4, 5 and 6)",
            "4, 5 and 6",
        ),
        ("random element out of (4 and 4)", "4"),
        ("join (1, 2 and 3) with \", \"", "1, 2, 3"),
        ("join (\"a\" and \"b\")", "ab"),
        ("split \"a,b,c\" at \",\"", "a, b and c"),
        ("size of (\"a, b\" split at \", \")", "2"),
        ("(1, 2, 3 and 2) except 2", "1 and 3"),
        ("(1, 5 and 9) where [input is more than 3]", "5 and 9"),
        ("(1 and 5) mapped using [input * 2]", "2 and 10"),
        ("integers from 1 to 4", "1, 2, 3 and 4"),
        ("integers from 3 to 1", "3, 2 and 1"),
        ("sum(1, 2, 3)", "6"),
        ("product(2, 3, 4)", "24"),
        ("sum((1, 2 and 3))", "6"),
        ("index of 5 in (4, 5 and 6)", "2"),
    ]);
    for yes in [
        "1 is in (1 and 2)",
        "3 is not in (1 and 2)",
        "\"b\" is in \"abc\"",
        "(1 and 2) contains 2",
        "2 is any of 1, 2 and 3",
        "2 is one of (1 and 2)",
        "5 isn't any of 1 and 2",
        "1 is any of 1 and 2 and 3 is 3",
    ] {
        assert!(check(yes), "{yes}");
    }
}

#[test]
fn text_expressions() {
    all_show(&[
        ("first 3 characters of \"héllo\"", "hél"),
        ("last 2 characters of \"hello\"", "lo"),
        ("first character of \"hello\"", "h"),
        ("characters 2 to 4 of \"hello\"", "ell"),
        ("part of \"hello\" between 2 and 3", "el"),
        ("substring of \"hello\" from characters 4 to 99", "lo"),
        ("character at 2 of \"hello\"", "e"),
        ("\"hi you\" in upper case", "HI YOU"),
        ("lowercase \"Hi YOU\"", "hi you"),
        ("\"hi yOU\" in proper case", "Hi YOU"),
        ("\"hi yOU\" in strict proper case", "Hi You"),
        ("trimmed \"  a b \"", "a b"),
        ("\"ab\" repeated 3 times", "ababab"),
        ("character count of \"héllo\"", "5"),
        ("index of \"L\" in \"hello\"", "3"),
        ("last index of \"l\" in \"hello\"", "4"),
        ("index of \"z\" in \"hello\"", "<none>"),
        ("words of \"give 5  \"", "give and 5"),
        ("first word of \"give 5 dirt\"", "give"),
        ("last word of \"give 5 dirt\"", "dirt"),
        ("word 2 of \"give 5 dirt\"", "5"),
        ("argument 2 of \"give 5 dirt\"", "5"),
        ("size of arguments of \"give 5 dirt\"", "3"),
        ("concat(\"a\", 1, \"b\")", "a1b"),
        ("\"5\" parsed as integer", "5"),
        ("\"5.5\" parsed as integer", "<none>"),
        ("\"5.5\" parsed as number", "5.5"),
        ("\"five\" parsed as number", "<none>"),
        ("\"yes\" parsed as boolean", "true"),
        ("\"5 minutes\" parsed as time span", "5 minutes"),
        ("\"diamond sword\" parsed as item", "diamond sword"),
        ("\"diamnd\" parsed as item", "<none>"),
        ("\"stone\" parsed as block", "stone"),
        ("\"2\" parsed as number + 1", "3"),
        (
            "\"give 5 dirt\" parsed as \"give %number% %item%\"",
            "5 and dirt",
        ),
        (
            "\"take 5 dirt\" parsed as \"give %number% %item%\"",
            "<none>",
        ),
    ]);
    all_play(&[
        (
            "set {_t} to \"a-b-A\"\nreplace all \"a\" in {_t} with \"x\"\nprint {_t}\nreplace first \"x\" with \"y\" in {_t}\nprint {_t}",
            "x-b-x, y-b-x",
        ),
        (
            "set {_t} to \"a-A\"\nreplace \"A\" in {_t} with \"x\" with case sensitivity\nprint {_t}",
            "a-x",
        ),
        (
            "set {_t::*} to \"ab\" and \"cd\"\nreplace \"b\" and \"c\" in {_t::*} with \"\"\nprint {_t::*}",
            "a and d",
        ),
    ]);
    assert!(check("\"Hello\" starts with \"he\""));
    assert!(check("\"Hello\" ends with \"LO\""));
    assert!(check("\"Hello\" does not start with \"lo\""));
    assert!(!check("\"\" parsed as number is set"));
}

#[test]
fn numbers_and_functions() {
    all_show(&[
        ("sin(90)", "1"),
        ("cos(180)", "-1"),
        ("round(tan(45), 5)", "1"),
        ("atan2(0, 1)", "90"),
        ("ln(exp(2))", "2"),
        ("log(1000)", "3"),
        ("log(8, 2)", "3"),
        ("clamp(15, 0, 10)", "10"),
        ("round(3.14159, 2)", "3.14"),
        ("round(1.005, 2)", "1.01"),
        ("rounded down 2.7", "2"),
        ("rounded up 2.1", "3"),
        ("toBase(255, 16)", "ff"),
        ("fromBase(\"ff\", 16)", "255"),
        ("formatNumber(1234567.5)", "1,234,567.5"),
        ("max(1, 9, 3)", "9"),
        ("difference between 3 and 10", "7"),
        ("5 if 1 is 1 else 6", "5"),
        ("5 if 1 is 2 else 6", "6"),
        ("{_x} otherwise 7", "7"),
        ("{_x} ? {_y} ? 7", "7"),
        ("whether 1 is 2", "false"),
    ]);
    for yes in [
        "5 is between 1 and 10",
        "5 is between 10 and 1",
        "11 is not between 1 and 10",
        "{_x} is not set",
        "1 is set",
    ] {
        assert!(check(yes), "{yes}");
    }
}

#[test]
fn time_expressions() {
    all_show(&[
        ("1 minute and 30 seconds", "1 minute and 30 seconds"),
        ("90 seconds + 30 seconds", "2 minutes"),
        ("2 hours / 30 minutes", "4"),
        ("minutes of 2 hours", "120"),
        ("1 day", "1 day"),
        ("unix timestamp of unix date of 5", "5"),
        ("date(2024, 2, 29) - date(2024, 2, 28)", "1 day"),
        (
            "date(2024, 3, 1, 14, 5) formatted as \"yyyy/MM/dd HH:mm\"",
            "2024/03/01 14:05",
        ),
        ("date(2023, 2, 29)", "Line 1: there is no such date"),
        ("difference between 1 minute and 30 seconds", "30 seconds"),
    ]);
    for yes in [
        "now is after 5 minutes ago",
        "now - 1 hour is before now",
        "5 minutes ago < now",
        "1 minute is less than 90 seconds",
        "time since 5 minutes ago is between 299 seconds and 301 seconds",
        "time until 5 minutes from now is between 299 seconds and 301 seconds",
        "10 minutes ago was more than 5 minutes ago",
        "1 minute ago was less than 5 minutes ago",
    ] {
        assert!(check(yes), "{yes}");
    }
    let log = play(
        "set {_t} to now\nwait 3 ticks\nif time since {_t} is at least 3 ticks:\n\tprint \"ok\"",
    );
    assert_eq!(log, ["ok"]);
}

#[test]
fn control_flow() {
    all_play(&[
        (
            "if 1 is 2: print 1\nelse if 1 is 1: print 2\nelse: print 3",
            "2",
        ),
        (
            "if any:\n\t1 is 2\n\t1 is 1\nthen:\n\tprint 1\nelse:\n\tprint 2",
            "1",
        ),
        (
            "if all:\n\t1 is 2\n\t1 is 1\nthen:\n\tprint 1\nelse:\n\tprint 2",
            "2",
        ),
        ("if:\n\t1 is 1\nthen run:\n\tprint 1", "1"),
        ("print 1 if 1 is 1\nprint 2 if 1 is 2", "1"),
        ("1 is 1:\n\tprint 1", "1"),
        (
            "set {_i} to 0\ndo while {_i} < 0:\n\tadd 1 to {_i}\nprint {_i}",
            "1",
        ),
        ("loop integers from 1 to 3:\n\tprint loop-value", "1, 2, 3"),
        (
            "loop 1 and 2:\n\tloop 3 and 4:\n\t\tprint \"%loop-value-1% %loop-value-2%\"",
            "1 3, 1 4, 2 3, 2 4",
        ),
        (
            "loop 3 times:\n\tloop 3 times:\n\t\tprint 1\n\t\texit 2 loops\nprint 2",
            "1, 2",
        ),
        (
            "loop 3 times:\n\tif loop-value is 2:\n\t\texit loop\n\tprint loop-value",
            "1",
        ),
        (
            "loop 2 times:\n\tloop 2 times:\n\t\tcontinue 1st loop\n\tprint 9\nprint 1",
            "1",
        ),
        // A condition alone leaves only the section it is in.
        (
            "loop 1, 2 and 3:\n\tloop-value is not 2\n\tprint loop-value\nprint 9",
            "1, 3, 9",
        ),
        ("if 1 is 1:\n\t1 is 2\n\tprint 1\nprint 2", "2"),
        (
            "for {_k}, {_v} in (5 and 6):\n\tprint \"%{_k}% %{_v}%\"\nfor each {_v} in (7 and 8):\n\tprint {_v}",
            "1 5, 2 6, 7, 8",
        ),
        (
            "loop 4, 5 and 6:\n\tprint \"%previous loop-value% %next loop-value% %loop-counter%\"",
            "<none> 5 1, 4 6 2, 5 <none> 3",
        ),
        (
            "set {_x} to 10\nincrease {_x} by 5\nreduce {_x} by 1\nprint {_x}",
            "14",
        ),
        ("1 is 2\nprint 1", ""),
    ]);
}

#[test]
fn commands_answer_chat() {
    let source = "command /give <amount: integer> [<item: text = \"dirt\">]:\n\
        \taliases: gimme\n\tusage: !give <amount> [item]\n\ttrigger:\n\
        \t\tprint \"%event-player% %{_amount}% %arg-2% %size of arguments%\"\n\n\
        command ?ping:\n\ttrigger:\n\t\tprint \"pong\"";
    let log = chat(
        source,
        &[
            "!give 5 big stone",
            "!GIMME 2",
            "!give x",
            "give 5",
            "?ping",
            "!giver 1",
        ],
    );
    assert_eq!(
        log,
        [
            "Steve 5 big stone 2",
            "Steve 2 dirt 2",
            "say /msg Steve !give <amount> [item]",
            "pong",
        ]
    );
}

#[test]
fn hostile_values_do_not_break_anything() {
    all_show(&[
        (
            "\"a\" repeated 999999999 times",
            "Line 1: this text has become too long",
        ),
        (
            "1000000000 random elements of (1 and 2)",
            "Line 1: this list has become too long",
        ),
        ("first (-5) characters of \"abc\"", "<none>"),
        ("characters -3 to -1 of \"abc\"", "<none>"),
        ("0th element of (1 and 2)", "<none>"),
        ("elements from -5 to -1 of (1 and 2)", "<none>"),
        ("round(5, 99999999999)", "5"),
        ("exp(99999)", "Line 1: this number has become too large"),
        (
            "unix date of 99999999999999999999",
            "+262142-12-31 23:59:59",
        ),
        ("index of \"\" in \"abc\"", "<none>"),
        ("index of \"ẞ\" in \"İẞ\"", "2"),
        ("split \"abc\" at \"\"", "a, b and c"),
    ]);
}

#[test]
fn counted_items_can_come_from_variables() {
    let drops = "set {_n} to 5\nset {_what} to \"dirt\"\ndrop {_n} of {_what}\ndrop {_n} dirt";
    let log = play(drops);
    assert_eq!(log.len(), 2);
    assert_eq!(log[0], log[1]);
}

#[test]
fn lists_and_searches_work_together() {
    all_show(&[
        (
            "first 2 elements of (all entities sorted by distance)",
            "Steve and zombie",
        ),
        (
            "reversed all mobs where [input is not a cow]",
            "librarian villager and zombie",
        ),
        (
            "(1, 2 and 3) where [input is in ((1 and 2) mapped using [input + 1])]",
            "2 and 3",
        ),
        (
            "join names of all mobs in radius 10 with \"/\"",
            "zombie/librarian villager",
        ),
        ("nearest cow within 1 block otherwise \"none\"", "none"),
        ("amount of (1, 2 and 3) except 2", "2"),
        ("amount of words of \"a b c\"", "3"),
    ]);
    for yes in [
        "any of 1, 2 and 3 is 2",
        "all of (1, 2 and 3) are less than 4",
        "none of 1 and 2 is 3",
        "nearest player is in radius 10 of bot and 1 is in (1 and 2)",
    ] {
        assert!(check(yes), "{yes}");
    }
    let log = play(
        "set {_l::*} to all entities\nremove all zombies from {_l::*}\nprint {_l::*}\n\
         sort {_l::*} in descending order by distance to input\nprint 1 if {_l::*} contains cow",
    );
    assert_eq!(log[0], "Steve, librarian villager and cow", "{log:?}");
}

fn with_others(source: &str, others: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let others: Vec<_> = (others.iter())
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    crate::script::check_syntax(source, &others)?;
    let fake = Fake::default();
    let stop = CancellationToken::new();
    let outcome = crate::script::run(
        source,
        &others,
        &stop,
        &FakeTeam::new(&[("Bot", &fake)], false),
        &Default::default(),
    );
    assert_eq!(outcome, Outcome::Finished, "{source}");
    Ok(fake.log.take())
}

#[test]
fn scripts_share_functions_unless_they_are_local() {
    let math = "options:\n\tby: 2\nfunction double(n: number) :: number:\n\
                \treturn times({_n}, {@by})\n\
                local function times(a, b):\n\treturn {_a} * {_b}\n\
                function fact(n: number) :: number:\n\tif {_n} < 2:\n\t\treturn 1\n\
                \treturn {_n} * fact({_n} - 1)\nprint \"not run\"";
    let play = |source| with_others(source, &[("Math", math), ("Broken", "function (((:\nfly")]);
    assert_eq!(play("print double(4)").unwrap(), ["8"]);
    assert_eq!(play("print fact(5)").unwrap(), ["120"]);
    // The script's own come first, and don't change the other's.
    let own = "function times(a, b):\n\treturn 0\nprint times(1, 1)\nprint double(1)";
    assert_eq!(play(own).unwrap(), ["0", "2"]);
    let e = play("print times(1, 2)").unwrap_err();
    assert!(e.contains("no function called times"), "{e}");
    assert!(
        play("print double()")
            .unwrap_err()
            .contains("takes 1 value")
    );
}

#[test]
fn functions_of_two_scripts_can_use_each_other() {
    let even = "function even(n):\n\tif {_n} is 0:\n\t\treturn \"yes\"\n\treturn odd({_n} - 1)";
    let odd = "function odd(n):\n\tif {_n} is 0:\n\t\treturn \"no\"\n\treturn even({_n} - 1)\n\
               print even(3)";
    assert_eq!(with_others(odd, &[("Even", even)]).unwrap(), ["no"]);
}

#[test]
fn mistakes_in_other_scripts_say_where_they_are() {
    let good = "function f():\n\treturn 1";
    let e = with_others("print f()", &[("A", good), ("B", good)]).unwrap_err();
    assert!(e.contains("\"A\" and \"B\""), "{e}");
    let e = with_others("print f()", &[("A", "function f():\n\tfly")]).unwrap_err();
    assert!(
        e.contains("mistake in \"A\"") && e.contains("Line 2"),
        "{e}"
    );
    // Only matters once it is used.
    assert!(with_others("print 1", &[("A", "function f():\n\tfly")]).is_ok());
    let fails = "function f():\n\t\n\topen \"a\" + 1";
    let log = with_others("f()", &[("A", fails)]).unwrap();
    assert!(log[0].starts_with("Line 3 of \"A\": "), "{log:?}");
}

#[test]
fn functions_give_back_the_type_they_say() {
    let f = |kind: &str, value: &str| {
        play(&format!(
            "function f() {kind}:\n\treturn {value}\nprint f()"
        ))
        .join(", ")
    };
    assert_eq!(f(":: number", "\"5\""), "5");
    assert_eq!(f("returns text", "5"), "5");
    assert_eq!(f(":: numbers", "1, 2 and 3"), "1, 2 and 3");
    assert!(f(":: number", "\"a\"").contains("should give back a number"));
    assert!(f(":: number", "1 and 2").contains("not a list"));
}
