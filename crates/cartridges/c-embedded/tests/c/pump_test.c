/*
 * Behaviour of the generated infusion pump controller (model/domain/pump.tuml).
 * Hand-written: it checks the generated code against the model, not against
 * itself. Built with the strictest warnings by tests/generate.rs.
 */
#include <stdio.h>
#include <string.h>

#include "pump.h"

static int failures = 0;

static void check(bool ok, int line, const char *what)
{
    if (!ok) {
        (void)printf("FAIL line %d: %s\n", line, what);
        failures++;
    }
}

#define CHECK(cond) check((cond), __LINE__, #cond)

/* Run a Pump through one alarm and back to Running. */
static void alarm_and_resume(pump_t *p)
{
    CHECK(pump_occlusion(p) == PUMP_OK);
    CHECK(p->therapy == PUMP_THERAPY_ALARMED);
    CHECK(p->alarm == ALARM_OCCLUSION);
    CHECK(pump_resume(p) == PUMP_NOT_ALLOWED);
    CHECK(pump_acknowledge(p) == PUMP_OK);
    CHECK(p->alarm == ALARM_NONE);
    CHECK(pump_resume(p) == PUMP_OK);
}

int main(void)
{
    pump_t p;
    pump_t before;

    /* Initial values and NULL arguments. */
    CHECK(pump_init(NULL) == PUMP_INVALID_ARGUMENT);
    CHECK(pump_init(&p) == PUMP_OK);
    CHECK(p.therapy == PUMP_THERAPY_IDLE);
    CHECK(p.rate == 0U && p.remaining == 0U && p.delivered == 0U);
    CHECK(p.alarm == ALARM_NONE && p.alarm_count == 0U);
    CHECK(pump_rules_hold(&p));
    CHECK(!pump_rules_hold(NULL));
    CHECK(pump_start(NULL) == PUMP_INVALID_ARGUMENT);

    /* Events not allowed in the current state change nothing. */
    before = p;
    CHECK(pump_start(&p) == PUMP_NOT_ALLOWED);
    CHECK(memcmp(&before, &p, sizeof p) == 0);

    /* Parameters outside their ranges are refused. */
    CHECK(pump_program(&p, 0, 100) == PUMP_OUT_OF_RANGE);
    CHECK(pump_program(&p, 1201, 100) == PUMP_OUT_OF_RANGE);
    CHECK(pump_program(&p, 600, 0) == PUMP_OUT_OF_RANGE);
    CHECK(pump_program(&p, 600, 5001) == PUMP_OUT_OF_RANGE);
    CHECK(pump_program(&p, -5, 100) == PUMP_OUT_OF_RANGE);
    CHECK(memcmp(&before, &p, sizeof p) == 0);

    /* A whole infusion: 25.0 ml in doses of at most 10.0 ml. */
    CHECK(pump_program(&p, 600, 250) == PUMP_OK);
    CHECK(p.therapy == PUMP_THERAPY_PROGRAMMED);
    CHECK(p.rate == 600U && p.remaining == 250U && p.delivered == 0U);
    CHECK(pump_start(&p) == PUMP_OK);
    CHECK(pump_tick(&p, 101) == PUMP_OUT_OF_RANGE);
    CHECK(pump_tick(&p, 100) == PUMP_OK);
    CHECK(p.remaining == 150U && p.delivered == 100U);
    CHECK(pump_adjust(&p, 1200) == PUMP_OK);
    CHECK(p.rate == 1200U && p.therapy == PUMP_THERAPY_RUNNING);
    CHECK(pump_tick(&p, 100) == PUMP_OK);
    CHECK(p.remaining == 50U && p.delivered == 200U);
    /* The last cycle delivers what remains, whatever the motor reports. */
    CHECK(pump_tick(&p, 100) == PUMP_OK);
    CHECK(p.therapy == PUMP_THERAPY_DONE);
    CHECK(p.remaining == 0U && p.delivered == 250U);
    CHECK(pump_tick(&p, 10) == PUMP_NOT_ALLOWED);
    CHECK(pump_finish(&p) == PUMP_OK);
    CHECK(p.therapy == PUMP_THERAPY_IDLE && p.rate == 0U);

    /* Pause and stop. */
    CHECK(pump_program(&p, 300, 1000) == PUMP_OK);
    CHECK(pump_start(&p) == PUMP_OK);
    CHECK(pump_pause(&p) == PUMP_OK);
    CHECK(pump_tick(&p, 10) == PUMP_NOT_ALLOWED);
    CHECK(pump_stop(&p) == PUMP_OK);
    CHECK(p.therapy == PUMP_THERAPY_IDLE && p.rate == 0U && p.remaining == 0U);

    /* Nine alarms are acknowledged; the tenth puts the pump out of service. */
    CHECK(pump_program(&p, 1200, 5000) == PUMP_OK);
    CHECK(pump_start(&p) == PUMP_OK);
    for (int i = 0; i < 9; i++) {
        alarm_and_resume(&p);
    }
    CHECK(p.alarm_count == 9U);
    CHECK(pump_air_detected(&p) == PUMP_OK);
    CHECK(p.therapy == PUMP_THERAPY_OUT_OF_SERVICE);
    CHECK(p.alarm == ALARM_AIR_IN_LINE && p.alarm_count == 9U);
    CHECK(pump_program(&p, 1, 1) == PUMP_NOT_ALLOWED);

    /* An event whose result would break a rule changes nothing. */
    CHECK(pump_init(&p) == PUMP_OK);
    p.therapy = PUMP_THERAPY_RUNNING;
    p.remaining = 2000U;
    p.delivered = 4000U; /* breaks "never more than programmed" */
    CHECK(!pump_rules_hold(&p));
    before = p;
    CHECK(pump_adjust(&p, 100) == PUMP_RULE_BROKEN);
    CHECK(memcmp(&before, &p, sizeof p) == 0);

    /* A condition that does not hold refuses the event. */
    CHECK(pump_init(&p) == PUMP_OK);
    p.therapy = PUMP_THERAPY_RUNNING;
    p.remaining = 50U;
    p.delivered = 4950U;
    CHECK(pump_rules_hold(&p));
    CHECK(pump_tick(&p, 10) == PUMP_REFUSED);

    if (failures == 0) {
        (void)printf("pump: all checks pass\n");
    }
    return (failures == 0) ? 0 : 1;
}
