#include "charger.h"

void charger_init(charger_t *c)
{
    c->state = CHARGER_IDLE;
    c->level = 0;
    c->faults = 0;
    c->cooling = false;
}

bool charger_plug(charger_t *c)
{
    switch (c->state) {
    case CHARGER_IDLE:
        if (c->level < 100) {
            c->state = CHARGER_CHARGING;
            return true;
        }
        break;
    default:
        break;
    }
    return false;
}

bool charger_tick(charger_t *c, uint8_t amount)
{
    switch (c->state) {
    case CHARGER_CHARGING:
        if (c->level + amount >= 100) {
            c->level = 100;
            c->state = CHARGER_FULL;
        } else {
            c->level += amount;
        }
        return true;
    default:
        break;
    }
    return false;
}

bool charger_unplug(charger_t *c)
{
    switch (c->state) {
    case CHARGER_CHARGING:
    case CHARGER_FULL:
        c->state = CHARGER_IDLE;
        return true;
    default:
        break;
    }
    return false;
}

bool charger_overheat(charger_t *c, int16_t temperature)
{
    switch (c->state) {
    case CHARGER_CHARGING:
        if (temperature > 60) {
            c->cooling = true;
            if (c->faults < 2) {
                c->faults++;
                c->state = CHARGER_FAULT;
            } else {
                c->faults = 3;
                c->state = CHARGER_LOCKED;
            }
            return true;
        }
        break;
    default:
        break;
    }
    return false;
}

bool charger_cooled(charger_t *c)
{
    switch (c->state) {
    case CHARGER_FAULT:
    case CHARGER_LOCKED:
        c->cooling = false;
        return true;
    default:
        break;
    }
    return false;
}

bool charger_serviced(charger_t *c)
{
    switch (c->state) {
    case CHARGER_LOCKED:
        if (!c->cooling) {
            c->faults = 0;
            c->state = CHARGER_IDLE;
            return true;
        }
        break;
    case CHARGER_FAULT:
        if (!c->cooling) {
            c->state = CHARGER_IDLE;
            return true;
        }
        break;
    default:
        break;
    }
    return false;
}
