//! The seam schema as a typed catalogue (`BACKENDS-ABI.md` §7).
//!
//! A [`Schema`] is one version of the wire: the tags it defines, each
//! with the node [`Layout`] it carries and its [`Standing`]. A
//! [`Catalogue`] is the overlap window a consumer reads (every version it
//! knows) and the one version it emits. The verifier, the reader and the
//! writer take their tags from here, so evolution is a declaration:
//!
//! - E1: a buffer whose version the catalogue does not hold is
//!   `bad_version`.
//! - E2: a tag the buffer's version does not define is `bad_tag`, so an
//!   addition in a later version is refused by an earlier one by tag.
//! - E3: a tag leaves in three steps, `Live` → `Deprecated` (with its
//!   replacement named, and no longer emitted) → `Removed`; [`Catalogue::faults`]
//!   refuses a skipped step.
//! - E5: the catalogue is the consumer side of a cross-version row: a
//!   consumer reads every version it holds and nothing else.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layout {
    Nil,
    Bool,
    Int,
    Float,
    Str,
    Bytes,
    Keyword,
    Symbol,
    List,
    Map,
}

impl Layout {
    pub const ALL: [Layout; 10] = [
        Layout::Nil,
        Layout::Bool,
        Layout::Int,
        Layout::Float,
        Layout::Str,
        Layout::Bytes,
        Layout::Keyword,
        Layout::Symbol,
        Layout::List,
        Layout::Map,
    ];

    /// The node code the walk and the reader dispatch on: the version 1
    /// tag of this layout, whatever byte a later version carries it in.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Layout::Nil => crate::ty::TAG_NIL,
            Layout::Bool => crate::ty::TAG_BOOL,
            Layout::Int => crate::ty::TAG_INT,
            Layout::Float => crate::ty::TAG_FLOAT,
            Layout::Str => crate::ty::TAG_STR,
            Layout::Bytes => crate::ty::TAG_BYTES,
            Layout::Keyword => crate::ty::TAG_KEYWORD,
            Layout::Symbol => crate::ty::TAG_SYMBOL,
            Layout::List => crate::ty::TAG_LIST,
            Layout::Map => crate::ty::TAG_MAP,
        }
    }

    #[must_use]
    pub fn of_code(code: u8) -> Option<Layout> {
        Layout::ALL.into_iter().find(|l| l.code() == code)
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Layout::Nil => "nil",
            Layout::Bool => "bool",
            Layout::Int => "int",
            Layout::Float => "float",
            Layout::Str => "str",
            Layout::Bytes => "bytes",
            Layout::Keyword => "keyword",
            Layout::Symbol => "symbol",
            Layout::List => "list",
            Layout::Map => "map",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Live,
    Deprecated { replacement: &'static str },
    Removed { replacement: &'static str },
}

impl Standing {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Standing::Live => "live",
            Standing::Deprecated { .. } => "deprecated",
            Standing::Removed { .. } => "removed",
        }
    }

    #[must_use]
    pub const fn replacement(self) -> Option<&'static str> {
        match self {
            Standing::Live => None,
            Standing::Deprecated { replacement } | Standing::Removed { replacement } => {
                Some(replacement)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag {
    pub code: u8,
    pub name: &'static str,
    pub layout: Layout,
    pub standing: Standing,
}

impl Tag {
    const fn live(code: u8, name: &'static str, layout: Layout) -> Tag {
        Tag {
            code,
            name,
            layout,
            standing: Standing::Live,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schema {
    pub version: u8,
    pub note: &'static str,
    pub tags: &'static [Tag],
}

impl Schema {
    /// The layout a buffer of this version carries under `code`: a live
    /// or deprecated tag reads, a removed or unknown one does not.
    #[must_use]
    pub fn layout_of(&self, code: u8) -> Option<Layout> {
        self.tags
            .iter()
            .find(|t| t.code == code && !matches!(t.standing, Standing::Removed { .. }))
            .map(|t| t.layout)
    }

    /// The byte this version emits for `layout`: its one live tag.
    #[must_use]
    pub fn wire(&self, layout: Layout) -> Option<u8> {
        self.tags
            .iter()
            .find(|t| t.layout == layout && t.standing == Standing::Live)
            .map(|t| t.code)
    }

    #[must_use]
    pub fn tag(&self, code: u8) -> Option<&'static Tag> {
        self.tags.iter().find(|t| t.code == code)
    }

    #[must_use]
    pub fn readable(&self) -> String {
        let mut codes: Vec<String> = self
            .tags
            .iter()
            .filter(|t| !matches!(t.standing, Standing::Removed { .. }))
            .map(|t| t.code.to_string())
            .collect();
        codes.sort();
        format!(
            "a tag version {} defines ({})",
            self.version,
            codes.join(", ")
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Catalogue {
    pub name: &'static str,
    pub schemas: &'static [Schema],
    pub emits: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaFault {
    NoSchema,
    VersionsOutOfOrder {
        before: u8,
        after: u8,
    },
    EmitsUnknown {
        emits: u8,
    },
    DuplicateCode {
        version: u8,
        code: u8,
    },
    LiveCount {
        version: u8,
        layout: Layout,
        live: usize,
    },
    NoReplacement {
        version: u8,
        code: u8,
        replacement: &'static str,
    },
    SkippedDeprecation {
        version: u8,
        code: u8,
    },
    Reused {
        version: u8,
        code: u8,
    },
    Vanished {
        version: u8,
        code: u8,
    },
}

impl fmt::Display for SchemaFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSchema => write!(f, "the catalogue holds no schema"),
            Self::VersionsOutOfOrder { before, after } => {
                write!(f, "version {after} follows {before}: versions rise by one")
            }
            Self::EmitsUnknown { emits } => {
                write!(f, "the catalogue emits version {emits}, which it does not hold")
            }
            Self::DuplicateCode { version, code } => {
                write!(f, "version {version} defines tag {code} twice")
            }
            Self::LiveCount {
                version,
                layout,
                live,
            } => write!(
                f,
                "version {version} has {live} live tags for {}, and needs one",
                layout.name()
            ),
            Self::NoReplacement {
                version,
                code,
                replacement,
            } => write!(
                f,
                "version {version} retires tag {code} for `{replacement}`, which it does not keep live"
            ),
            Self::SkippedDeprecation { version, code } => write!(
                f,
                "version {version} removes tag {code}, which the version before did not deprecate"
            ),
            Self::Reused { version, code } => write!(
                f,
                "version {version} gives tag {code} a new meaning; a retired code is never reused"
            ),
            Self::Vanished { version, code } => write!(
                f,
                "version {version} drops tag {code}; a retired tag stays as a removed row"
            ),
        }
    }
}

impl Catalogue {
    #[must_use]
    pub fn schema(&self, version: u8) -> Option<&'static Schema> {
        self.schemas.iter().find(|s| s.version == version)
    }

    #[must_use]
    pub fn emitting(&self) -> &'static Schema {
        self.schema(self.emits)
            .unwrap_or_else(|| panic!("catalogue `{}` emits a version it holds", self.name))
    }

    #[must_use]
    pub fn versions(&self) -> Vec<u8> {
        self.schemas.iter().map(|s| s.version).collect()
    }

    /// Every way this catalogue breaks the evolution law; empty when it
    /// holds. The ratchet's static half: the measured half (no live
    /// emitter of a retired tag) is the matrix's.
    #[must_use]
    pub fn faults(&self) -> Vec<SchemaFault> {
        let mut out = Vec::new();
        if self.schemas.is_empty() {
            return vec![SchemaFault::NoSchema];
        }
        for pair in self.schemas.windows(2) {
            if pair[1].version != pair[0].version.wrapping_add(1) {
                out.push(SchemaFault::VersionsOutOfOrder {
                    before: pair[0].version,
                    after: pair[1].version,
                });
            }
        }
        if self.schema(self.emits).is_none() {
            out.push(SchemaFault::EmitsUnknown { emits: self.emits });
        }
        for s in self.schemas {
            let mut seen = std::collections::BTreeSet::new();
            for t in s.tags {
                if !seen.insert(t.code) {
                    out.push(SchemaFault::DuplicateCode {
                        version: s.version,
                        code: t.code,
                    });
                }
                if let Some(replacement) = t.standing.replacement() {
                    let kept = s
                        .tags
                        .iter()
                        .any(|r| r.name == replacement && r.standing == Standing::Live);
                    if !kept {
                        out.push(SchemaFault::NoReplacement {
                            version: s.version,
                            code: t.code,
                            replacement,
                        });
                    }
                }
            }
            for layout in Layout::ALL {
                let live = s
                    .tags
                    .iter()
                    .filter(|t| t.layout == layout && t.standing == Standing::Live)
                    .count();
                if live != 1 {
                    out.push(SchemaFault::LiveCount {
                        version: s.version,
                        layout,
                        live,
                    });
                }
            }
        }
        for pair in self.schemas.windows(2) {
            let (before, after) = (&pair[0], &pair[1]);
            for old in before.tags {
                match after.tag(old.code) {
                    None => out.push(SchemaFault::Vanished {
                        version: after.version,
                        code: old.code,
                    }),
                    Some(new) if new.name != old.name || new.layout != old.layout => {
                        out.push(SchemaFault::Reused {
                            version: after.version,
                            code: old.code,
                        });
                    }
                    Some(new) => {
                        let step = matches!(
                            (old.standing, new.standing),
                            (Standing::Live, Standing::Removed { .. })
                        );
                        if step {
                            out.push(SchemaFault::SkippedDeprecation {
                                version: after.version,
                                code: old.code,
                            });
                        }
                        let revived = matches!(old.standing, Standing::Removed { .. })
                            && !matches!(new.standing, Standing::Removed { .. });
                        if revived {
                            out.push(SchemaFault::Reused {
                                version: after.version,
                                code: old.code,
                            });
                        }
                    }
                }
            }
        }
        out
    }
}

const V1_TAGS: &[Tag] = &[
    Tag::live(0, "nil", Layout::Nil),
    Tag::live(1, "bool", Layout::Bool),
    Tag::live(2, "int", Layout::Int),
    Tag::live(3, "float", Layout::Float),
    Tag::live(4, "str", Layout::Str),
    Tag::live(5, "bytes", Layout::Bytes),
    Tag::live(6, "keyword", Layout::Keyword),
    Tag::live(7, "symbol", Layout::Symbol),
    Tag::live(8, "list", Layout::List),
    Tag::live(9, "map", Layout::Map),
];

pub const V1: Schema = Schema {
    version: 1,
    note: "The first wire: ten node tags, one per layout, every one live.",
    tags: V1_TAGS,
};

/// The catalogue every shipped backend reads and emits.
pub const SHIPPING: Catalogue = Catalogue {
    name: "shipping",
    schemas: &[V1],
    emits: 1,
};

const FIXTURE_V2_TAGS: &[Tag] = &[
    Tag::live(0, "nil", Layout::Nil),
    Tag::live(1, "bool", Layout::Bool),
    Tag {
        code: 2,
        name: "int",
        layout: Layout::Int,
        standing: Standing::Deprecated {
            replacement: "int64",
        },
    },
    Tag::live(3, "float", Layout::Float),
    Tag::live(4, "str", Layout::Str),
    Tag::live(5, "bytes", Layout::Bytes),
    Tag::live(6, "keyword", Layout::Keyword),
    Tag::live(7, "symbol", Layout::Symbol),
    Tag::live(8, "list", Layout::List),
    Tag::live(9, "map", Layout::Map),
    Tag::live(10, "int64", Layout::Int),
];

/// The overlap window's proof: a version 2 that adds tag 10 for integers
/// and deprecates tag 2, so the matrix runs a real v1 emitter against a
/// v2 consumer, a v2 emitter against a v1 consumer, and an addition
/// against a version that predates it. No shipped backend emits it.
pub const OVERLAP_FIXTURE: Catalogue = Catalogue {
    name: "overlap-fixture",
    schemas: &[
        V1,
        Schema {
            version: 2,
            note: "Fixture: integers move to tag 10 (`int64`); tag 2 is deprecated for it.",
            tags: FIXTURE_V2_TAGS,
        },
    ],
    emits: 2,
};

pub const CATALOGUES: &[Catalogue] = &[SHIPPING, OVERLAP_FIXTURE];

#[must_use]
pub fn catalogue(name: &str) -> Option<Catalogue> {
    CATALOGUES.iter().copied().find(|c| c.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_declared_catalogue_keeps_the_evolution_law() {
        for c in CATALOGUES {
            assert_eq!(c.faults(), vec![], "{}", c.name);
        }
    }

    #[test]
    fn version_one_carries_each_layout_under_its_own_code() {
        for layout in Layout::ALL {
            assert_eq!(V1.wire(layout), Some(layout.code()));
            assert_eq!(V1.layout_of(layout.code()), Some(layout));
            assert_eq!(Layout::of_code(layout.code()), Some(layout));
        }
        assert_eq!(V1.layout_of(10), None);
    }

    #[test]
    fn the_fixture_emits_its_replacement_and_still_reads_the_deprecated_tag() {
        let v2 = OVERLAP_FIXTURE.emitting();
        assert_eq!(v2.version, 2);
        assert_eq!(v2.wire(Layout::Int), Some(10));
        assert_eq!(v2.layout_of(2), Some(Layout::Int));
        assert_eq!(v2.layout_of(10), Some(Layout::Int));
        assert_eq!(catalogue("overlap-fixture"), Some(OVERLAP_FIXTURE));
        assert_eq!(catalogue("v9"), None);
    }

    const LIVE_INT: &[Tag] = &[Tag::live(2, "int", Layout::Int)];

    fn only_int(faults: Vec<SchemaFault>) -> Vec<SchemaFault> {
        faults
            .into_iter()
            .filter(
                |f| !matches!(f, SchemaFault::LiveCount { layout, .. } if *layout != Layout::Int),
            )
            .collect()
    }

    #[test]
    fn removing_a_live_tag_without_deprecating_it_first_is_refused() {
        const GONE: &[Tag] = &[
            Tag {
                code: 2,
                name: "int",
                layout: Layout::Int,
                standing: Standing::Removed {
                    replacement: "int64",
                },
            },
            Tag::live(10, "int64", Layout::Int),
        ];
        let c = Catalogue {
            name: "skip",
            schemas: &[
                Schema {
                    version: 1,
                    note: "",
                    tags: LIVE_INT,
                },
                Schema {
                    version: 2,
                    note: "",
                    tags: GONE,
                },
            ],
            emits: 2,
        };
        assert_eq!(
            only_int(c.faults()),
            vec![SchemaFault::SkippedDeprecation {
                version: 2,
                code: 2
            }]
        );
    }

    #[test]
    fn a_dropped_row_a_reused_code_and_a_missing_replacement_are_each_refused() {
        const DROPPED: &[Tag] = &[Tag::live(10, "int64", Layout::Int)];
        const REUSED: &[Tag] = &[Tag::live(2, "count", Layout::Int)];
        const ORPHAN: &[Tag] = &[
            Tag {
                code: 2,
                name: "int",
                layout: Layout::Int,
                standing: Standing::Deprecated {
                    replacement: "int64",
                },
            },
            Tag::live(11, "int128", Layout::Int),
        ];
        let pair = |tags: &'static [Tag]| -> [Schema; 2] {
            [
                Schema {
                    version: 1,
                    note: "",
                    tags: LIVE_INT,
                },
                Schema {
                    version: 2,
                    note: "",
                    tags,
                },
            ]
        };
        let faults_of = |schemas: &'static [Schema]| {
            only_int(
                Catalogue {
                    name: "t",
                    schemas,
                    emits: 2,
                }
                .faults(),
            )
        };
        let dropped: &'static [Schema] = Box::leak(Box::new(pair(DROPPED)));
        let reused: &'static [Schema] = Box::leak(Box::new(pair(REUSED)));
        let orphan: &'static [Schema] = Box::leak(Box::new(pair(ORPHAN)));
        assert_eq!(
            faults_of(dropped),
            vec![SchemaFault::Vanished {
                version: 2,
                code: 2
            }]
        );
        assert_eq!(
            faults_of(reused),
            vec![SchemaFault::Reused {
                version: 2,
                code: 2
            }]
        );
        assert_eq!(
            faults_of(orphan),
            vec![SchemaFault::NoReplacement {
                version: 2,
                code: 2,
                replacement: "int64"
            }]
        );
    }

    #[test]
    fn versions_rise_by_one_and_the_emitted_version_is_held() {
        let c = Catalogue {
            name: "gap",
            schemas: &[
                Schema {
                    version: 1,
                    note: "",
                    tags: LIVE_INT,
                },
                Schema {
                    version: 3,
                    note: "",
                    tags: LIVE_INT,
                },
            ],
            emits: 4,
        };
        let faults = only_int(c.faults());
        assert!(faults.contains(&SchemaFault::VersionsOutOfOrder {
            before: 1,
            after: 3
        }));
        assert!(faults.contains(&SchemaFault::EmitsUnknown { emits: 4 }));
    }
}
