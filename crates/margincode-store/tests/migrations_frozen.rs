//! Applied migrations must never change: sqlx stores each one's checksum, and a daemon whose
//! migration file differs from the applied one refuses to start. A new migration gets a new file
//! and a new line here; an old one is never edited, not even a comment.

use sha2::{Digest, Sha256};

const FROZEN: &[(&str, &str)] = &[
    (
        "0001_init.sql",
        "ef796e90014d2bf5e53013b5a9901966b6242e33f2ea8aa1f28c30b9fd4f15a6",
    ),
    (
        "0002_index.sql",
        "92a4d06a91f2f5727124116deb53f0fdb3e1be69a531f86354010651a617a297",
    ),
    (
        "0003_semantic.sql",
        "12861b75a06fa6e773704ab8e5ef80ad67ed59ab3e82105a750e7a2ff0e37d21",
    ),
    (
        "0004_receipts.sql",
        "e51f4b540aa1b953023692a049fda3ae9a764d2b944cb5018f1271cc172061d4",
    ),
    (
        "0005_freshness.sql",
        "1cdc14d6ee358684e9a1bda3b5fc920104af6d23056947c9de641be10362c8cd",
    ),
    (
        "0006_budget.sql",
        "770a0a0a8bc2bd317f738aaf05670b8d3654611f57805f4592e44cc00407b104",
    ),
    (
        "0007_expand.sql",
        "c045b53f829c71f6fe5a323262def293784dbd970dede98c381ad564bed0d2ad",
    ),
    (
        "0008_flow.sql",
        "0a0052066db35d59d98949af111fd713fb7eb8397999144da757d5378dad3d6d",
    ),
    (
        "0009_index_scopes.sql",
        "21e7514176de8773b08b36c752fe7bec0a3e98a0c28e26ca6d0ef0878d15293c",
    ),
    (
        "0010_claims.sql",
        "d7e413712145af625af15a9a70e7fa7962f1d867f1ea6daabdb3dd96e550008c",
    ),
    (
        "0011_backup.sql",
        "79f7ed255ccd74f6eeb50a3b53b7377dc9d1d326f4a4fea37157f6e27d5a28e0",
    ),
    (
        "0012_prune.sql",
        "2aa96e308cb448714689f0150bf9e2f4019d533740a06bec3e70077b8160c67a",
    ),
    (
        "0013_pack_mode.sql",
        "bad9d6dbbd0700cb895c1ecced2b05ec1d63d1846c9eb2759ae1baad4c1f1f75",
    ),
    (
        "0014_events.sql",
        "6025ba9e81cccf2c92df051eacd7e8925f7b21cf159f61e6e211beb1d75ded8e",
    ),
    (
        "0015_carried_approvals.sql",
        "43b110398790701fa4b1bb36ac366dce92347f628b1691d1c547bf4fd7bcd078",
    ),
    (
        "0016_convention_checks.sql",
        "0e620b9d3ec05a672de632d7e14d0e2bdccb6982f3b640db6d68b12e6b562de5",
    ),
    (
        "0017_checks.sql",
        "a35282593f0ca2598fbf2f72a118f8b2e5bfa22d29f1f0c9ad0867f5af0ebf92",
    ),
    (
        "0018_derived.sql",
        "899b2c685df6866c49cecd3a2e34d4ddca8f456610d247e091f918754a5e243b",
    ),
    (
        "0019_code_fts.sql",
        "edaca9127b1da383e607f22ce67b3bb132d3ef999f226e715f99407ee29ce64f",
    ),
    (
        "0020_constants.sql",
        "eb90ab46cf77ea193401f0ee43fe69c1e18ebe08c962f8ea63f59c73c077b80f",
    ),
    (
        "0021_overlay.sql",
        "891098c74d7f8fc6871a1b3346f112353a01ef444f565e15ff53c1b9931271a6",
    ),
    (
        "0022_routing.sql",
        "d44c0d4d9187703dae27e923a55fdb71c4ae574ac6e3185004bf57fb13f4c2ed",
    ),
    (
        "0023_repos.sql",
        "89bd7e1ec2203faa46008c2411d631dd0f315ceca957f3e3e3ba75ca9bf97165",
    ),
    (
        "0024_max_open.sql",
        "aa9c6af8b459061dd5eddddc18ba836a47d4a89b00cd43f8f8ed58b7cdf62779",
    ),
    (
        "0025_backup_branch.sql",
        "ec974b76e8a984d6443c4d4f30362e2c409d0da2b19c05fb7e77fd4bb7e9af94",
    ),
    (
        "0026_backlog_after.sql",
        "808eb6c4a393325f164e613096aa11862a708c7555b4ddeb1f3431796ca5a4f5",
    ),
    (
        "0027_targets.sql",
        "7c457e6a871430f368681b9c41d0c20979422d7ca5c5ea0c2d004fa3d1caf13a",
    ),
    (
        "0028_managed_profiles.sql",
        "3959651db4db0d330c393eb9549b9affbe9783d7ccec216fb56b08e7533b2ca8",
    ),
    (
        "0029_backup_advance.sql",
        "898a09b437b5f0d8627328ef6737c9629de17b5886706ff62a870f43c8ad03a9",
    ),
    (
        "0030_backlog_propose.sql",
        "d46654a405f20befd0c17f01fb6409b00a83991e10e33824cc375247b367d355",
    ),
    (
        "0031_verdicts.sql",
        "925a4293ef68f04928791d957d03e422ab0cd18d74e0b647025fa212e210cdef",
    ),
    (
        "0032_promote.sql",
        "8be5c64ce701b66ce2a582fe7e760190892b139963aa079e0e7f03b0ab2ab038",
    ),
    (
        "0033_constitution.sql",
        "db351b643a823c4fe2c29b907f451d2dc8879d2075dff1737a190a5222755008",
    ),
    (
        "0034_pack_outcomes.sql",
        "5c517d24f93479fe157ed8568ae2ebfd486c865aac1e4da9c9f7e4bac68c8c96",
    ),
    (
        "0035_conflict.sql",
        "c45d47783df36c854995b2d6cc3b4afb7c5b9e929595b48d760cbe6c6a70b6c2",
    ),
    (
        "0036_question.sql",
        "48394650af1da73b2ddf24c9498cb153584980b69c7254763c6df7b99e31c685",
    ),
    (
        "0037_paused.sql",
        "d84d9b317f35fc51701f0d65504e0a6330eb2a69dd25120899c31fc173b6ecda",
    ),
    (
        "0038_draft.sql",
        "2f6fa57ffc55d38d4615c6d7d1b9e9ae0776edd913ce0625f4ed6816be5f3295",
    ),
    (
        "0039_agent_sessions.sql",
        "c44560e0bd339e877674a4759d70c4bdafcfd5488cbf4fa17f927e3a8155fedc",
    ),
    (
        "0040_held.sql",
        "ae2cd35b8e8fc21b9708f1d9f21f040de8f6a95a418686872ec73314993a7c1a",
    ),
    (
        "0041_events_kind.sql",
        "93632574e0bc4b2a11d4d6470f3b20389d57d3991e8b61dcbab6db6817ddf8ee",
    ),
    (
        "0042_provenance.sql",
        "a1155666f994a170c86225ee4fc0858cd8beb0e29873c2efc5a4809451a86eb8",
    ),
    (
        "0043_suspect.sql",
        "0d12565ac2df1c9764f4af0011569a7c326236bf9b378fe5f92d081bcc5defdc",
    ),
    (
        "0044_file_moves.sql",
        "25be146978fd1f36aa4b7d6b84962aeddcdad56f12f2d86bc48c8dde2755824e",
    ),
    (
        "0045_removed.sql",
        "a6552b8269b423042798ba5b13d8ce57fbd6f33757467a958d955e2a417347ad",
    ),
    (
        "0046_builds_on.sql",
        "30d839870e2974410e48ee813afb6437de48cfa6485aeb93a797068e417b2eab",
    ),
    (
        "0047_said.sql",
        "5aa87cd63d5cda103b045ca86f42d05a6e7942d852ab6ed8951f237be7296c27",
    ),
];

#[test]
fn applied_migrations_are_byte_for_byte_unchanged() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".sql"))
        .collect();
    files.sort();
    for (name, want) in FROZEN {
        let bytes = std::fs::read(dir.join(name))
            .unwrap_or_else(|e| panic!("{name}: {e} (a migration was deleted or renamed)"));
        let got = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(
            &got, want,
            "{name} changed. Applied migrations are immutable: revert it and put the change in a new migration"
        );
    }
    for f in &files {
        assert!(
            FROZEN.iter().any(|(n, _)| n == f),
            "{f} is not in FROZEN: add (\"{f}\", \"<sha256>\") once the migration is final"
        );
    }
}
