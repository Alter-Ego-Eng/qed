#include "door.h"

void door_init(door_t *d)
{
    d->state = DOOR_CLOSED;
    d->timer = 0;
    d->opened = false;
}

bool door_open(door_t *d)
{
    switch (d->state) {
    case DOOR_CLOSED:
        d->timer = DOOR_TRAVEL_TICKS;
        d->state = DOOR_OPENING;
        return true;
    default:
        break;
    }
    return false;
}

/* One tick of travel: the timer counts down to the open position. */
bool door_tick(door_t *d)
{
    switch (d->state) {
    case DOOR_OPENING:
        if (d->timer > 1) {
            d->timer = d->timer - 1;
        } else {
            d->opened = true;
            d->state = DOOR_OPEN;
        }
        return true;
    default:
        break;
    }
    return false;
}

/* The motor reports a jam: the timer now keeps the error code. */
bool door_jam(door_t *d, uint8_t code)
{
    switch (d->state) {
    case DOOR_OPENING:
        d->timer = code;
        d->state = DOOR_FAULT;
        return true;
    default:
        break;
    }
    return false;
}

/* A broken motor is cleared only by service. */
bool door_reset(door_t *d)
{
    switch (d->state) {
    case DOOR_FAULT:
        if (d->timer != DOOR_BROKEN_MOTOR) {
            d->state = DOOR_CLOSED;
            return true;
        }
        break;
    default:
        break;
    }
    return false;
}

bool door_close(door_t *d)
{
    switch (d->state) {
    case DOOR_OPEN:
        d->state = DOOR_CLOSED;
        return true;
    default:
        break;
    }
    return false;
}
