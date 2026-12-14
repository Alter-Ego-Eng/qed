/*
 * Behaviour of the generated temperature probe (model/domain/probe.tuml):
 * two operations are bridges, implemented here as an integrator binds them
 * to libraries; two are library operations, generated from the model. Hand-written: it checks the generated code against the
 * model, with the same scenarios as the no_std Rust test. Built with the
 * strictest warnings by scripts/check-embedded.sh.
 */
#include <stdio.h>
#include <string.h>

#include "probe.h"

static int failures = 0;

static void check(bool ok, int line, const char *what)
{
    if (!ok) {
        (void)printf("FAIL line %d: %s\n", line, what);
        failures++;
    }
}

#define CHECK(cond) check((cond), __LINE__, #cond)

/* How the test library behaves: meeting its contracts, refusing, or
   breaking them. */
typedef enum { GOOD, PICKY, BROKEN } mode_t_;
static mode_t_ mode = GOOD;

/* The median of three or more values. */
bool probe_median(const int32_t values[], uint32_t values_count, int32_t *result)
{
    int32_t sorted[5];
    if ((mode == PICKY) || (values_count < 3U) || (values_count > 5U)) {
        return false;
    }
    if (mode == BROKEN) {
        *result = 5000;
        return true;
    }
    for (uint32_t i = 0U; i < values_count; i++) {
        sorted[i] = values[i];
    }
    for (uint32_t i = 1U; i < values_count; i++) {
        for (uint32_t j = i; (j > 0U) && (sorted[j - 1U] > sorted[j]); j--) {
            const int32_t t = sorted[j];
            sorted[j] = sorted[j - 1U];
            sorted[j - 1U] = t;
        }
    }
    *result = sorted[values_count / 2U];
    return true;
}

/* A linear calibration from 0..4095 to -40..125. */
int32_t probe_celsius(int32_t raw)
{
    return (mode == BROKEN) ? 500 : -40 + raw * 165 / 4095;
}

/* A probe with a full window of these samples. */
static void ready(probe_t *p, const int32_t values[5])
{
    CHECK(probe_init(p) == PROBE_OK);
    for (int i = 0; i < 5; i++) {
        CHECK(probe_sample(p, values[i]) == PROBE_OK);
    }
}

int main(void)
{
    probe_t p;
    probe_t before;
    const int32_t window[5] = {100, 4000, 2047, 300, 2100};
    const int32_t small[5] = {1, 2, 3, 4, 5};

    /* Initial values and NULL arguments. */
    CHECK(probe_init(NULL) == PROBE_INVALID_ARGUMENT);
    CHECK(probe_filter(NULL) == PROBE_INVALID_ARGUMENT);
    CHECK(probe_init(&p) == PROBE_OK);
    CHECK(p.reading == PROBE_READING_SAMPLING);
    CHECK(p.samples_count == 0U);
    CHECK((p.filtered == 0U) && (p.temperature == 0) && (p.status == STATUS_MEASURING));
    CHECK(p.margin == 0U);

    /* Samples are filtered, then converted. */
    ready(&p, window);
    CHECK(p.reading == PROBE_READING_FILTERING);
    CHECK(p.samples_count == 5U);
    CHECK(probe_filter(&p) == PROBE_OK);
    CHECK(p.reading == PROBE_READING_CONVERTING);
    CHECK(p.filtered == 2047U);
    CHECK(p.drift == 2000); /* the last sample minus the first */
    CHECK(p.samples_count == 0U);
    CHECK(probe_convert(&p) == PROBE_OK);
    CHECK(p.reading == PROBE_READING_SAMPLING);
    CHECK((p.temperature == 42) && (p.status == STATUS_STABLE));
    CHECK(p.margin == 1997U);

    /* Library operations: a reading near a fault limit, then an open sensor. */
    {
        const int32_t high[5] = {3000, 3990, 3990, 3990, 4095};
        ready(&p, high);
        CHECK(probe_filter(&p) == PROBE_OK);
        CHECK(probe_convert(&p) == PROBE_OK);
        CHECK((p.status == STATUS_STABLE) && (p.margin == 10U));
        const int32_t open[5] = {0, 4, 9, 2000, 7};
        ready(&p, open);
        CHECK(probe_filter(&p) == PROBE_OK);
        CHECK(p.filtered == 7U);
        CHECK(p.drift == 7);
        CHECK(probe_convert(&p) == PROBE_OK);
        CHECK((p.status == STATUS_FAULTY) && (p.margin == 0U) && (p.temperature == -40));
    }

    /* A refusing operation refuses the event, and changes nothing. */
    ready(&p, small);
    mode = PICKY;
    before = p;
    CHECK(probe_filter(&p) == PROBE_REFUSED);
    CHECK(memcmp(&p, &before, sizeof p) == 0);

    /* A result outside its contract breaks a rule, and changes nothing. */
    mode = BROKEN;
    CHECK(probe_filter(&p) == PROBE_RULE_BROKEN);
    CHECK(memcmp(&p, &before, sizeof p) == 0);
    mode = GOOD;
    CHECK(probe_filter(&p) == PROBE_OK);
    mode = BROKEN;
    before = p;
    CHECK(probe_convert(&p) == PROBE_RULE_BROKEN);
    CHECK(memcmp(&p, &before, sizeof p) == 0);
    mode = GOOD;

    /* Events out of order, and parameters out of range. */
    CHECK(probe_init(&p) == PROBE_OK);
    CHECK(probe_filter(&p) == PROBE_NOT_ALLOWED);
    CHECK(probe_convert(&p) == PROBE_NOT_ALLOWED);
    CHECK(probe_sample(&p, 4096) == PROBE_OUT_OF_RANGE);
    ready(&p, small);
    CHECK(probe_sample(&p, 1) == PROBE_NOT_ALLOWED);
    CHECK(probe_fail(&p) == PROBE_OK);
    CHECK((p.reading == PROBE_READING_SAMPLING) && (p.status == STATUS_FAULTY));
    CHECK(p.samples_count == 0U);

    if (failures == 0) {
        (void)printf("probe: all checks passed\n");
    }
    return (failures == 0) ? 0 : 1;
}
