/* A battery charger, written by hand in the switch-on-state idiom. */
#ifndef CHARGER_H
#define CHARGER_H

#include <stdbool.h>
#include <stdint.h>

typedef enum {
    CHARGER_IDLE,
    CHARGER_CHARGING,
    CHARGER_FULL,
    CHARGER_FAULT,
    CHARGER_LOCKED     /* after three overheats: service needed */
} charger_state_t;

typedef struct {
    charger_state_t state;
    uint8_t level;     /* percent */
    uint8_t faults;    /* overheats since power-on */
    bool cooling;
} charger_t;

void charger_init(charger_t *c);
bool charger_plug(charger_t *c);
bool charger_tick(charger_t *c, uint8_t amount);
bool charger_unplug(charger_t *c);
bool charger_overheat(charger_t *c, int16_t temperature);
bool charger_cooled(charger_t *c);
bool charger_serviced(charger_t *c);

#endif
