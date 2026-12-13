/*
 * Behaviour of the generated pool (model/fixtures/pool.tuml): operations of
 * a class, whose bodies read the object's attributes, called by its
 * transitions. Hand-written: it checks the generated code against the
 * model, with the same scenario as the no_std Rust test. Built with the
 * strictest warnings by scripts/check-embedded.sh.
 */
#include <stdio.h>

#include "pool.h"

static int failures = 0;

static void check(bool ok, int line, const char *what)
{
    if (!ok) {
        (void)printf("FAIL line %d: %s\n", line, what);
        failures++;
    }
}

#define CHECK(cond) check((cond), __LINE__, #cond)

int main(void)
{
    pool_t p;
    CHECK(pool_init(&p) == POOL_OK);
    /* A small pool: fewer than 18 spare slots, no reservation. */
    CHECK(pool_grow(&p, 15) == POOL_OK);
    CHECK(pool_reserve(&p) == POOL_REFUSED);
    /* 18 slots: the share is every slot (fewer than 19). */
    CHECK(pool_grow(&p, 3) == POOL_OK);
    CHECK(pool_reserve(&p) == POOL_OK);
    CHECK(p.reserved == 18U);
    CHECK(pool_reserve(&p) == POOL_REFUSED);
    /* A larger pool: each reservation takes 10. */
    CHECK(pool_grow(&p, 100) == POOL_OK);
    CHECK(pool_reserve(&p) == POOL_OK);
    CHECK(p.reserved == 28U);
    CHECK(pool_rules_hold(&p));
    if (failures == 0) {
        (void)printf("pool: all checks passed\n");
    }
    return (failures == 0) ? 0 : 1;
}
