Step 32d (first part): the self cartridge generates `children` and
`children_mut` for every recursive abstract class of the metamodels
(`Expr`, procedure `Value`, transformation `Term`); the hand-written walks
in `qed_model::expr` and `qed_cartridge_api::procedure` now use them, so a
new kind of expression is walked by every generic pass without editing them.
