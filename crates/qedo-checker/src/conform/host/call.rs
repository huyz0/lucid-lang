//! Which parameter of a method takes which argument of an action. Names decide
//! where they can: two numbers in the wrong order would test the wrong thing.
use super::{Holds, Host, Kind, Method, Param};

/// What an action gives to the method that is bound to it.
pub(in crate::conform) struct Call<'a> {
    /// The actor, if it has several copies: then the number of the copy.
    pub actor: Option<&'a str>,
    /// What tells its copies apart: a number, or a name of the model.
    pub copy: Kind,
    pub args: &'a [(String, Kind)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::conform) enum From {
    /// Go: `context.Context`.
    Context,
    /// The number of the copy.
    Actor,
    Argument(usize),
}

/// The arguments in the order of the method, with its parameters if the files
/// show them.
pub(in crate::conform) type Passed<'a> = Vec<(From, Option<&'a Param>)>;

/// The methods that can set the state, and which of its variables goes into
/// which parameter.
type Started<'a> = (Vec<&'a Method>, Vec<(usize, Option<&'a Param>)>);

pub(super) fn plain(name: &str) -> String {
    name.replace('_', "").to_lowercase()
}

impl Kind {
    fn shown(self) -> &'static str {
        match self {
            Self::Bool => "true or false",
            Self::Int => "a whole number",
            Self::Name => "text",
        }
    }
}

impl Param {
    /// Go can leave out the name.
    pub fn blank(&self) -> bool {
        matches!(self.name.as_str(), "" | "_")
    }

    /// Whether it has this name, where upper case and `_` make no difference.
    pub fn is_called(&self, name: &str) -> bool {
        plain(&self.name) == plain(name)
    }

    /// The name for a message, or else the type.
    fn shown(&self) -> &str {
        if self.blank() {
            &self.ty
        } else {
            &self.name
        }
    }

    /// TypeScript: `{ n, kid }` has no name and may have no type.
    fn shown_type(&self) -> &str {
        if self.ty.is_empty() {
            "an object"
        } else {
            &self.ty
        }
    }

    fn required(&self) -> bool {
        !self.optional && !self.rest
    }
}

impl Call<'_> {
    /// The order of the model, for a method that the files do not show.
    pub fn in_order(&self) -> Vec<From> {
        let actor = self.actor.map(|_| From::Actor);
        let args = (0..self.args.len()).map(From::Argument);
        actor.into_iter().chain(args).collect()
    }

    fn kind(&self, from: From) -> Option<Kind> {
        match from {
            From::Context => None,
            From::Actor => Some(self.copy),
            From::Argument(i) => Some(self.args[i].1),
        }
    }

    /// What tells the copies of the actor apart, for a message.
    pub fn number(&self) -> String {
        let what = match self.copy {
            Kind::Name => "name",
            _ => "number",
        };
        format!("the {what} of the {}", self.actor.unwrap_or_default())
    }

    /// Whether a parameter is called like the actor, or the number of any copy.
    fn names_actor(&self, param: &Param) -> (bool, bool) {
        let name = plain(&param.name);
        let actor = plain(self.actor.unwrap_or_default());
        let named = self.copy == Kind::Name;
        let own = name == actor
            || name == format!("{actor}id")
            || named && name == format!("{actor}name");
        (
            own,
            own || name == "id" || name == "actor" || named && name == "name",
        )
    }

    /// Says what goes into a parameter if its name does not say that.
    pub fn guess(&self, from: From, param: &Param) -> Option<String> {
        match from {
            // Go: the body cannot read `_`.
            From::Actor if param.name == "_" => {
                Some(format!("The method does not use {}.", self.number()))
            }
            From::Context => None,
            _ if param.blank() => None,
            From::Actor => (!self.names_actor(param).1)
                .then(|| format!("{} is {}.", param.name, self.number())),
            From::Argument(i) => {
                let name = &self.args[i].0;
                (plain(name) != plain(&param.name))
                    .then(|| format!("{} is {name} of the action.", param.name))
            }
        }
    }

    /// Finds the parameter for each argument, or says why that is not clear.
    fn fit<'a>(&self, method: &'a Method) -> Result<Passed<'a>, String> {
        let Some(params) = &method.params else {
            return Ok(self
                .in_order()
                .into_iter()
                .map(|from| (from, None))
                .collect());
        };
        let mut given: Vec<Option<From>> = params
            .iter()
            .map(|p| (p.holds == Holds::Context).then_some(From::Context))
            .collect();
        let mut unnamed = Vec::new();
        for (i, (name, _)) in self.args.iter().enumerate() {
            // The very name first. `a_b` and `ab` can be two parameters.
            let alike = |p: &&Param| plain(&p.name) == plain(name);
            let alone = params.iter().filter(alike).count() == 1
                && self
                    .args
                    .iter()
                    .filter(|a| plain(&a.0) == plain(name))
                    .count()
                    == 1;
            let at = params
                .iter()
                .position(|p| p.name == *name)
                .or_else(|| params.iter().position(|p| alone && alike(&p)));
            match at {
                Some(at) => given[at] = Some(From::Argument(i)),
                None => unnamed.push(i),
            }
        }
        let open = |given: &[Option<From>]| -> Vec<usize> {
            let free = |i: &usize| given[*i].is_none() && params[*i].required();
            (0..params.len()).filter(free).collect()
        };
        let blank = |i: &usize| params[*i].blank();
        let mut left = open(&given);
        if self.actor.is_some() {
            // Its own name first. Else it takes the only parameter of a method
            // for an action without arguments.
            let named = |own: bool| {
                (0..params.len()).find(|i| {
                    let param = &params[*i];
                    let (actor, any) = self.names_actor(param);
                    // `id?: string` can be the id of something else.
                    let sure = match self.copy {
                        Kind::Name => param.holds != Holds::Other && param.holds.takes(Kind::Name),
                        _ => param.holds.number().is_some(),
                    };
                    let any = any && !own && (param.required() || sure);
                    given[*i].is_none() && (actor || any)
                })
            };
            let at = named(true)
                .or_else(|| named(false))
                .or(match left.as_slice() {
                    [at] if self.args.is_empty() => Some(*at),
                    [at, ..] if left.iter().all(blank) && left.len() > unnamed.len() => Some(*at),
                    _ => None,
                });
            if let Some(at) = at {
                given[at] = Some(From::Actor);
                left = open(&given);
            }
        }
        let sure = left.iter().all(blank)
            || left.len() == 1 && (self.actor.is_none() || given.contains(&Some(From::Actor)));
        if left.len() == unnamed.len() && sure {
            for (at, i) in left.drain(..).zip(unnamed.drain(..)) {
                given[at] = Some(From::Argument(i));
            }
        }
        let list = |names: Vec<&str>| names.join(", ");
        if let Some(i) = unnamed.first() {
            let takes = params.iter().filter(|p| p.holds != Holds::Context);
            let takes = list(takes.map(Param::shown).collect());
            let takes = if takes.is_empty() {
                "nothing".to_owned()
            } else {
                takes
            };
            // TypeScript: `{ n, kid }`
            // An object may hold the values.
            let object = |i: &usize| params[*i].holds == Holds::Never && !params[*i].text();
            let advice = if left.iter().any(object) {
                "Bind a small method that takes each value as a parameter"
            } else if left.is_empty() {
                // One that a call can leave out takes nothing by guess.
                let (_, kind) = self.args[*i];
                let could = |(p, from): (&Param, &Option<From>)| {
                    from.is_none() && !p.required() && p.holds.takes(kind)
                };
                let bind = if params.iter().zip(&given).any(could) {
                    "Give both the same name, or bind"
                } else {
                    "Bind"
                };
                return Err(format!(
                    "takes {takes}, but not the parameter {} of the action. \
                     {bind} a small method that takes it",
                    self.args[*i].0
                ));
            } else {
                "Give both the same name"
            };
            return Err(format!(
                "takes {takes}, so it is not clear where the parameter {} of the action goes. \
                 {advice}",
                self.args[*i].0
            ));
        }
        if !left.is_empty() {
            let hint = match self.actor {
                Some(actor) if left.len() == 1 && !given.contains(&Some(From::Actor)) => {
                    format!(
                        "If that is {}, call it {}. Otherwise bind",
                        self.number(),
                        actor.to_lowercase()
                    )
                }
                _ => "Bind".to_owned(),
            };
            return Err(format!(
                "also takes {}, which the action does not have. {hint} a small method without it",
                list(left.iter().map(|i| params[*i].shown()).collect())
            ));
        }
        let mut passed = Vec::new();
        let mut skipped = None;
        for (param, from) in params.iter().zip(given) {
            let Some(from) = from else {
                skipped = skipped.or(Some(param.shown()));
                continue;
            };
            if let Some(name) = skipped {
                return Err(format!(
                    "takes {name} before {}. Bind a small method without it",
                    param.shown()
                ));
            }
            if let Some(kind) = self.kind(from).filter(|kind| !param.holds.takes(*kind)) {
                let wanted = kind.shown();
                let what = match from {
                    From::Argument(i) => format!("the parameter {} of the action", self.args[i].0),
                    _ => self.number(),
                };
                let name = if param.blank() {
                    "a parameter"
                } else {
                    &param.name
                };
                let ty = param.shown_type();
                return Err(format!(
                    "takes {name} as {ty}, but {what} is {wanted}. \
                     Bind a small method that takes that"
                ));
            }
            passed.push((from, Some(param)));
        }
        Ok(passed)
    }
}

impl Host {
    /// The method that a call means, and what goes into its parameters. `None`
    /// if the files do not show it, as for one that the type inherits. `holds`
    /// says whether a parameter can hold every value of an argument.
    pub fn method(
        &self,
        name: &str,
        call: &Call,
        holds: &dyn Fn(From, &Param) -> bool,
    ) -> Result<Option<(&Method, Passed<'_>)>, String> {
        let mut found = Vec::new();
        let mut problem = None;
        for method in self.methods(name) {
            match call.fit(method) {
                Ok(passed) => found.push((method, passed)),
                Err(e) => problem = problem.or(Some(e)),
            }
        }
        // The names decide, whatever the types. TypeScript has one body for all.
        let guesses = |(_, passed): &(&Method, Passed)| {
            let guessed = |(from, param): &&(From, Option<&Param>)| {
                matches!(from, From::Argument(_))
                    && param.is_some_and(|param| call.guess(*from, param).is_some())
            };
            passed.iter().filter(guessed).count()
        };
        let several = || {
            format!(
                " has several methods called {name} that could take these arguments, and they \
                 differ. Bind a small method with a name of its own"
            )
        };
        if self.closest {
            let fewest = found.iter().map(guesses).min();
            found.retain(|one| Some(guesses(one)) == fewest);
        }
        let large = |(_, passed): &(&Method, Passed)| {
            let mut all = passed.iter();
            all.all(|(from, param)| param.is_none_or(|param| holds(*from, param)))
        };
        if found.iter().any(large) {
            found.retain(large);
        }
        // One without the number is often a shorter way to call the other. But it
        // comes before one that only may take the number.
        let rank = |(_, passed): &(&Method, Passed)| {
            let actor = passed.iter().find(|p| p.0 == From::Actor);
            actor.map_or(1, |(from, param)| {
                let guess = param.and_then(|param| call.guess(*from, param));
                2 * usize::from(guess.is_some())
            })
        };
        let best = found.iter().map(rank).min();
        found.retain(|one| Some(rank(one)) == best);
        // The compiler prefers the very types of the arguments, except in TypeScript.
        let exact = |(method, passed): &(&Method, Passed)| {
            method.params.as_ref().is_some_and(|params| {
                params.len() == passed.len()
                    && params
                        .iter()
                        .all(|p| !p.rest && (p.holds == Holds::Context || p.exact))
            })
        };
        if self.closest && found.iter().any(exact) {
            found.retain(exact);
        }
        let Some((first, passed)) = found.first() else {
            return problem.map_or(Ok(None), |e| Err(format!(".{name} {e}")));
        };
        let guess = |(from, param): &(From, Option<&Param>)| call.guess(*from, (*param)?);
        let same = |(m, p): &(&Method, Passed)| {
            (&m.gives, m.throws) == (&first.gives, first.throws)
                && p.len() == passed.len()
                && p.iter()
                    .zip(passed)
                    .all(|(a, b)| a.0 == b.0 && guess(a) == guess(b))
        };
        if !found.iter().all(same) {
            return Err(several());
        }
        let kinds: Vec<_> = passed.iter().filter_map(|p| call.kind(p.0)).collect();
        let chosen: Vec<_> = found.iter().map(|(method, _)| *method).collect();
        if self.unsure(name, &kinds, &chosen) {
            return Err(several());
        }
        Ok(Some(found.swap_remove(0)))
    }

    /// Java and Kotlin: the compiler goes by types, and could come to another
    /// method than the chosen ones, whose names fit better.
    fn unsure(&self, name: &str, args: &[Kind], chosen: &[&Method]) -> bool {
        let other = |method: &Method| {
            method.takes(args) && !chosen.iter().any(|one| std::ptr::eq(*one, method))
        };
        self.closest
            && self.methods(name).iter().any(other)
            && !chosen.iter().all(|method| method.precise(args.len()))
    }

    /// The methods that can set the state, and its variables in the order of
    /// their parameters. That is the order in which the binding lists them,
    /// unless every parameter has the name of a variable.
    pub fn start(
        &self,
        name: &str,
        state: &[(String, Kind)],
        holds: &dyn Fn(usize, &Param) -> bool,
    ) -> Result<Started<'_>, String> {
        let listed: Vec<_> = (0..state.len()).collect();
        let mut found = Vec::new();
        let mut problem = None;
        for method in self.methods(name) {
            match method.place(state) {
                Ok(passed) => {
                    let kinds: Vec<_> = passed.iter().map(|(i, _)| state[*i].1).collect();
                    found.push((method, passed, method.exact(&kinds)));
                }
                Err(e) => problem = problem.or(Some(e)),
            }
        }
        // One that takes the state comes before one that sets a fixed state.
        if found.iter().any(|(_, passed, _)| !passed.is_empty()) {
            found.retain(|(_, passed, _)| !passed.is_empty());
        }
        // The names decide, whatever the types.
        let named = |passed: &[(usize, Option<&Param>)]| {
            let same = |(i, param): &&(usize, Option<&Param>)| {
                param.is_some_and(|param| plain(&param.name) == plain(&state[*i].0))
            };
            passed.iter().filter(same).count()
        };
        let most = found.iter().map(|(_, passed, _)| named(passed)).max();
        if self.closest {
            found.retain(|(_, passed, _)| Some(named(passed)) == most);
        }
        if self.closest && found.iter().any(|(_, _, exact)| *exact) {
            found.retain(|(_, _, exact)| *exact);
        }
        let all = |passed: &Vec<(usize, Option<&Param>)>| {
            let mut all = passed.iter();
            all.all(|(i, param)| param.is_none_or(|param| holds(*i, param)))
        };
        if found.iter().any(|(_, passed, _)| all(passed)) {
            found.retain(|(_, passed, _)| all(passed));
        }
        let Some((_, first, _)) = found.first() else {
            let listed = listed.into_iter().map(|i| (i, None)).collect();
            return problem.map_or(Ok((Vec::new(), listed)), Err);
        };
        let first = first.clone();
        let several = "has several methods of that name that could take the state. \
                       Bind a small method with a name of its own";
        let order = |passed: &[(usize, Option<&Param>)]| -> Vec<usize> {
            passed.iter().map(|p| p.0).collect()
        };
        if found.iter().any(|(_, p, _)| order(p) != order(&first)) {
            return Err(several.to_owned());
        }
        let kinds: Vec<_> = first.iter().map(|(i, _)| state[*i].1).collect();
        let chosen: Vec<_> = found.into_iter().map(|f| f.0).collect();
        if self.unsure(name, &kinds, &chosen) {
            return Err(several.to_owned());
        }
        Ok((chosen, first))
    }
}

impl Method {
    /// The adapter gives each parameter a value of its very type.
    fn precise(&self, args: usize) -> bool {
        self.params.as_ref().is_some_and(|params| {
            let typed = |p: &Param| !p.rest && p.holds != Holds::Other && !p.ty.ends_with('?');
            params.len() == args && params.iter().all(typed)
        })
    }

    /// Which variable of the state goes into which parameter.
    fn place(&self, state: &[(String, Kind)]) -> Result<Vec<(usize, Option<&Param>)>, String> {
        let Some(params) = &self.params else {
            return Ok((0..state.len()).map(|i| (i, None)).collect());
        };
        let params = params.iter().filter(|p| p.holds != Holds::Context);
        let params: Vec<_> = params.collect();
        if params.is_empty() {
            return Ok(Vec::new());
        }
        let variable = |param: &Param| {
            let name = plain(&param.name);
            let mut alike = (0..state.len()).filter(|i| plain(&state[*i].0) == name);
            alike.next().filter(|_| alike.next().is_none())
        };
        let named: Vec<_> = params.iter().map(|param| variable(param)).collect();
        let all = (0..state.len()).all(|i| named.contains(&Some(i)));
        let mut passed = Vec::new();
        let mut rest = None;
        for (at, param) in params.iter().enumerate() {
            let variable = if all {
                named[at]
            } else {
                // Without all names, the order must agree with those there are.
                if let Some(i) = named[at].filter(|i| *i != at) {
                    let missing = (0..state.len()).find(|i| !named.contains(&Some(*i)));
                    return Err(format!(
                        "takes {}, but no parameter has the name of the variable {}. \
                         Bind a small method whose parameters have the names of all variables",
                        state[i].0,
                        missing.map_or("", |i| &state[i].0)
                    ));
                }
                Some(at).filter(|at| *at < state.len())
            };
            match variable {
                Some(_) if passed.len() < at => {
                    return Err(format!(
                        "takes {} before {}. Bind a small method that takes only the state",
                        params[passed.len()].shown(),
                        param.shown()
                    ));
                }
                Some(i) => passed.push((i, Some(*param))),
                None if param.required() => {
                    return Err(format!(
                        "also takes {}, which is no variable of the model. \
                         Bind a small method that takes only the state",
                        param.shown()
                    ));
                }
                None => {}
            }
            rest = Some(*param).filter(|p| p.rest);
        }
        if rest.is_some() {
            passed.extend((passed.len()..state.len()).map(|i| (i, rest)));
        }
        if let Some((name, _)) = state.get(passed.len()).filter(|_| !all) {
            return Err(format!(
                "has no parameter for the variable {name}. \
                 Bind a small method with a parameter for each variable"
            ));
        }
        for (i, param) in &passed {
            let (name, kind) = &state[*i];
            if let Some(param) = param.filter(|param| !param.holds.takes(*kind)) {
                return Err(format!(
                    "takes {} as {}, but the variable {name} is {}. \
                     Bind a small method that takes that",
                    param.shown(),
                    param.shown_type(),
                    kind.shown()
                ));
            }
        }
        Ok(passed)
    }
}
