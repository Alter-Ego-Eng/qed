/*
 * Behaviour of the generated basket (model/fixtures/basket.tuml): sums over
 * its list of items, in a rule and in effects. Hand-written: it checks the
 * generated code against the model, with the same scenario as the no_std
 * Rust test. Built with the strictest warnings by scripts/check-embedded.sh.
 */
#include <stdio.h>

#include "basket.h"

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
    basket_t b;
    CHECK(basket_init(&b) == BASKET_OK);
    /* An empty basket weighs 0 and has no heavy item. */
    CHECK(basket_weigh(&b) == BASKET_OK);
    CHECK((b.heavy == 0U) && (b.load == 0U));
    CHECK(basket_put(&b, 30) == BASKET_OK);
    CHECK(basket_put(&b, 40) == BASKET_OK);
    CHECK(basket_put(&b, 10) == BASKET_OK);
    CHECK(basket_put(&b, 51) == BASKET_OUT_OF_RANGE);
    CHECK(basket_weigh(&b) == BASKET_OK);
    /* One item above 30; each item counts twice its weight plus 10. */
    CHECK(b.heavy == 1U);
    CHECK(b.load == 190U);
    /* Eight items of 50 weigh 400: the most the rule allows. */
    CHECK(basket_empty(&b) == BASKET_OK);
    for (int i = 0; i < 8; i++) {
        CHECK(basket_put(&b, 50) == BASKET_OK);
    }
    CHECK(basket_put(&b, 50) == BASKET_REFUSED);
    CHECK(basket_weigh(&b) == BASKET_OK);
    CHECK((b.heavy == 8U) && (b.load == 880U));
    CHECK(basket_rules_hold(&b));
    if (failures == 0) {
        (void)printf("basket: all checks passed\n");
    }
    return (failures == 0) ? 0 : 1;
}
