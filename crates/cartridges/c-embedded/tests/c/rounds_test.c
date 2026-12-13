/*
 * Behaviour of the generated counter (model/fixtures/rounds.tuml): its
 * position is computed in rounds, the count less 7 as many times as
 * possible. Hand-written: it checks the generated code against the model,
 * with the same scenario as the no_std Rust test. Built with the strictest
 * warnings by scripts/check-embedded.sh.
 */
#include <stdio.h>

#include "rounds.h"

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
    counter_t c;
    CHECK(counter_init(NULL) == ROUNDS_INVALID_ARGUMENT);
    CHECK(counter_init(&c) == ROUNDS_OK);
    CHECK(c.count == 0U);
    CHECK(c.position == 0U);
    /* Every tick keeps the position at the count modulo 7. */
    for (uint32_t i = 1U; i <= 1000U; i++) {
        CHECK(counter_tick(&c) == ROUNDS_OK);
        CHECK(c.count == i);
        CHECK(c.position == (i % 7U));
        CHECK(counter_rules_hold(&c));
    }
    /* At 1000 the count is full: the tick is refused, nothing changes. */
    CHECK(counter_tick(&c) == ROUNDS_REFUSED);
    CHECK(c.count == 1000U);
    CHECK(c.position == 6U);
    /* A position that does not follow the count breaks the rule. */
    c.position = 2U;
    CHECK(!counter_rules_hold(&c));
    if (failures == 0) {
        (void)printf("rounds: all checks passed\n");
    }
    return (failures == 0) ? 0 : 1;
}
