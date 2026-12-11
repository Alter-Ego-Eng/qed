/* A door controller, hand-written (fixture of qed translate, step 20c).
   The field timer is reused: while the door opens it counts down the
   ticks of travel; after a jam it holds the error code. */
#ifndef DOOR_H
#define DOOR_H

#include <stdbool.h>
#include <stdint.h>

/* Ticks of travel from closed to open. */
#define DOOR_TRAVEL_TICKS 5U
/* The error code of a broken motor: only service clears it. */
#define DOOR_BROKEN_MOTOR (7)
#define DOOR_MAX(a, b) ((a) > (b) ? (a) : (b))

typedef enum { DOOR_CLOSED, DOOR_OPENING, DOOR_OPEN, DOOR_FAULT } door_state_t;

typedef struct {
    door_state_t state;
    uint8_t timer;
    bool opened;
} door_t;

void door_init(door_t *d);
bool door_open(door_t *d);
bool door_tick(door_t *d);
bool door_jam(door_t *d, uint8_t code);
bool door_reset(door_t *d);
bool door_close(door_t *d);

#endif
