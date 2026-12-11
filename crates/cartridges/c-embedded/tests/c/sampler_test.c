/*
 * Behaviour of the generated sensor sampler (model/domain/sampler.tuml): a
 * window of at most 8 readings. Hand-written: it checks the generated code
 * against the model, with the same scenarios as the no_std Rust test. Built
 * with the strictest warnings by scripts/check-embedded.sh.
 */
#include <stdio.h>
#include <string.h>

#include "sampler.h"

static int failures = 0;

static void check(bool ok, int line, const char *what)
{
    if (!ok) {
        (void)printf("FAIL line %d: %s\n", line, what);
        failures++;
    }
}

#define CHECK(cond) check((cond), __LINE__, #cond)

/* A full window of these readings. */
static void fill(sampler_t *s, const int32_t values[8])
{
    CHECK(sampler_init(s) == SAMPLER_OK);
    for (int i = 0; i < 8; i++) {
        CHECK(sampler_sample(s, values[i]) == SAMPLER_OK);
    }
}

int main(void)
{
    sampler_t s;
    sampler_t before;

    /* Initial values and NULL arguments. */
    CHECK(sampler_init(NULL) == SAMPLER_INVALID_ARGUMENT);
    CHECK(sampler_init(&s) == SAMPLER_OK);
    CHECK(s.sampling == SAMPLER_SAMPLING_COLLECTING);
    CHECK(s.readings_count == 0U);
    CHECK(s.limit == 800U && s.total == 0U && s.level == LEVEL_NORMAL);
    CHECK(sampler_rules_hold(&s));
    CHECK(!sampler_rules_hold(NULL));
    CHECK(sampler_sample(NULL, 1) == SAMPLER_INVALID_ARGUMENT);

    /* The window fills up and keeps its sum. */
    {
        const int32_t values[7] = {10, 20, 30, 40, 50, 60, 70};
        for (int i = 0; i < 7; i++) {
            CHECK(sampler_sample(&s, values[i]) == SAMPLER_OK);
            CHECK(s.readings_count == (uint8_t)(i + 1));
            CHECK(s.sampling == SAMPLER_SAMPLING_COLLECTING);
        }
        CHECK(sampler_sample(&s, 80) == SAMPLER_OK);
        CHECK(s.sampling == SAMPLER_SAMPLING_FULL);
        CHECK(s.readings_count == 8U);
        for (int i = 0; i < 8; i++) {
            CHECK(s.readings[i] == (uint16_t)(10 * (i + 1)));
        }
        CHECK(s.total == 360U);
        /* A full window takes no more readings. */
        before = s;
        CHECK(sampler_sample(&s, 1) == SAMPLER_NOT_ALLOWED);
        CHECK(memcmp(&s, &before, sizeof s) == 0);
    }

    /* Readings out of range are refused. */
    CHECK(sampler_init(&s) == SAMPLER_OK);
    before = s;
    CHECK(sampler_sample(&s, -1) == SAMPLER_OUT_OF_RANGE);
    CHECK(sampler_sample(&s, 1001) == SAMPLER_OUT_OF_RANGE);
    CHECK(sampler_sample(&s, INT32_MAX) == SAMPLER_OUT_OF_RANGE);
    CHECK(memcmp(&s, &before, sizeof s) == 0);

    /* A reading above the limit raises the alarm. */
    {
        const int32_t values[8] = {100, 200, 900, 300, 0, 0, 0, 1000};
        fill(&s, values);
        CHECK(sampler_check(&s) == SAMPLER_OK);
        CHECK(s.sampling == SAMPLER_SAMPLING_ALARMED && s.level == LEVEL_ALARM);
        CHECK(sampler_rules_hold(&s));
        CHECK(sampler_reset(&s) == SAMPLER_OK);
        CHECK(s.sampling == SAMPLER_SAMPLING_COLLECTING && s.level == LEVEL_NORMAL);
        CHECK(s.readings_count == 0U && s.total == 0U);
    }

    /* A quiet window stays normal. */
    {
        const int32_t values[8] = {800, 800, 800, 800, 800, 800, 800, 800};
        fill(&s, values);
        CHECK(s.total == 6400U);
        CHECK(sampler_check(&s) == SAMPLER_OK);
        CHECK(s.sampling == SAMPLER_SAMPLING_FULL && s.level == LEVEL_NORMAL);
        CHECK(sampler_reset(&s) == SAMPLER_OK);
        CHECK(sampler_check(&s) == SAMPLER_NOT_ALLOWED);
    }

    /* The rules are checked on the elements: a broken window is detected. */
    {
        const int32_t values[8] = {1, 2, 3, 4, 5, 6, 7, 8};
        fill(&s, values);
        s.readings[3] = 2000U;
        CHECK(!sampler_rules_hold(&s));
        s.readings[3] = 4U;
        s.readings_count = 9U;
        CHECK(!sampler_rules_hold(&s));
    }

    /* The high readings: those above the floor, in their order. */
    {
        const int32_t values[8] = {10, 900, 30, 850, 50, 60, 70, 1000};
        uint16_t found[8] = {0U};
        uint8_t count = 99U;
        fill(&s, values);
        CHECK(sampler_high_readings(&s, 800, found, &count) == SAMPLER_OK);
        CHECK(count == 3U && found[0] == 900U && found[1] == 850U && found[2] == 1000U);
        CHECK(sampler_high_readings(&s, 1000, found, &count) == SAMPLER_OK && count == 0U);
        CHECK(sampler_high_readings(&s, 0, found, &count) == SAMPLER_OK && count == 8U);
        /* The floor is a precondition; pointers must not be NULL. */
        CHECK(sampler_high_readings(&s, 1001, found, &count) == SAMPLER_OUT_OF_RANGE);
        CHECK(sampler_high_readings(&s, -1, found, &count) == SAMPLER_OUT_OF_RANGE);
        CHECK(sampler_high_readings(NULL, 800, found, &count) == SAMPLER_INVALID_ARGUMENT);
        CHECK(sampler_high_readings(&s, 800, NULL, &count) == SAMPLER_INVALID_ARGUMENT);
        CHECK(sampler_high_readings(&s, 800, found, NULL) == SAMPLER_INVALID_ARGUMENT);
    }

    if (failures == 0) {
        (void)printf("sampler: all checks passed\n");
    }
    return (failures == 0) ? 0 : 1;
}
