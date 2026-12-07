// Behaviour of the generated infusion pump module (model/domain/pump.tuml).
// Hand-written: it checks the generated RTL against the model, not against
// itself, with the same scenarios as the C test of the embedded target.
// Run by scripts/check-hardware.sh with Verilator (--binary --assert).
module pump_tb;
    import pump_pkg::*;

    logic clk = 1'b0;
    logic rst = 1'b1;
    pump_event_t ev = PUMP_EV_NONE;
    logic signed [31:0] program_new_rate = 0;
    logic signed [31:0] program_volume = 0;
    logic signed [31:0] tick_dose = 0;
    logic signed [31:0] adjust_new_rate = 0;
    logic [10:0] rate;
    logic [12:0] remaining;
    logic [12:0] delivered;
    alarm_t alarm;
    logic [3:0] alarm_count;
    pump_therapy_t therapy;
    pump_status_t status;
    int failures = 0;

    pump dut (.*);

    always #5 clk = ~clk;

    // One event in one clock cycle; the status is valid after it.
    task automatic step(input pump_event_t e);
        ev = e;
        @(posedge clk);
        #1;
        ev = PUMP_EV_NONE;
    endtask

    task automatic check(input logic ok, input string what);
        if (!ok) begin
            $display("FAIL: %s (state %s, status %s)", what, therapy.name(), status.name());
            failures++;
        end
    endtask

    task automatic program_pump(input int new_rate, input int volume);
        program_new_rate = new_rate;
        program_volume = volume;
        step(PUMP_EV_PROGRAM);
    endtask

    task automatic tick(input int dose);
        tick_dose = dose;
        step(PUMP_EV_TICK);
    endtask

    task automatic alarm_and_resume();
        step(PUMP_EV_OCCLUSION);
        check(status == PUMP_OK && therapy == PUMP_THERAPY_ALARMED, "occlusion alarms");
        check(alarm == ALARM_OCCLUSION, "the alarm is an occlusion");
        step(PUMP_EV_RESUME);
        check(status == PUMP_NOT_ALLOWED, "resume needs an acknowledgement");
        step(PUMP_EV_ACKNOWLEDGE);
        check(status == PUMP_OK && alarm == ALARM_NONE, "acknowledge clears the alarm");
        step(PUMP_EV_RESUME);
        check(status == PUMP_OK && therapy == PUMP_THERAPY_RUNNING, "resume");
    endtask

    initial begin
        // Reset: initial values.
        @(posedge clk);
        #1;
        rst = 1'b0;
        check(therapy == PUMP_THERAPY_IDLE, "reset to Idle");
        check(rate == 0 && remaining == 0 && delivered == 0, "reset values");
        check(alarm == ALARM_NONE && alarm_count == 0, "reset alarm");

        // No event: nothing changes.
        step(PUMP_EV_NONE);
        check(therapy == PUMP_THERAPY_IDLE && status == PUMP_OK, "no event");

        // Not allowed in this state.
        step(PUMP_EV_START);
        check(status == PUMP_NOT_ALLOWED && therapy == PUMP_THERAPY_IDLE, "start from Idle");

        // Parameters outside their ranges.
        program_pump(0, 100);
        check(status == PUMP_OUT_OF_RANGE, "rate 0");
        program_pump(1201, 100);
        check(status == PUMP_OUT_OF_RANGE, "rate 1201");
        program_pump(600, 5001);
        check(status == PUMP_OUT_OF_RANGE, "volume 5001");
        program_pump(-5, 100);
        check(status == PUMP_OUT_OF_RANGE, "negative rate");
        check(therapy == PUMP_THERAPY_IDLE && rate == 0, "nothing changed");

        // A whole infusion.
        program_pump(600, 250);
        check(status == PUMP_OK && therapy == PUMP_THERAPY_PROGRAMMED, "program");
        check(rate == 600 && remaining == 250 && delivered == 0, "programmed values");
        step(PUMP_EV_START);
        check(therapy == PUMP_THERAPY_RUNNING, "start");
        tick(101);
        check(status == PUMP_OUT_OF_RANGE, "dose 101");
        tick(100);
        check(remaining == 150 && delivered == 100, "first dose");
        adjust_new_rate = 1200;
        step(PUMP_EV_ADJUST);
        check(rate == 1200 && therapy == PUMP_THERAPY_RUNNING, "adjust");
        tick(100);
        check(remaining == 50 && delivered == 200, "second dose");
        tick(100);
        check(therapy == PUMP_THERAPY_DONE && remaining == 0 && delivered == 250, "last dose");
        tick(10);
        check(status == PUMP_NOT_ALLOWED, "no dose when done");
        step(PUMP_EV_FINISH);
        check(therapy == PUMP_THERAPY_IDLE && rate == 0, "finish");

        // Pause and stop.
        program_pump(300, 1000);
        step(PUMP_EV_START);
        step(PUMP_EV_PAUSE);
        tick(10);
        check(status == PUMP_NOT_ALLOWED, "no dose when paused");
        step(PUMP_EV_STOP);
        check(therapy == PUMP_THERAPY_IDLE && rate == 0 && remaining == 0, "stop");

        // Nine alarms are acknowledged; the tenth puts the pump out of service.
        program_pump(1200, 5000);
        step(PUMP_EV_START);
        repeat (9) alarm_and_resume();
        check(alarm_count == 9, "nine alarms counted");
        step(PUMP_EV_AIR_DETECTED);
        check(therapy == PUMP_THERAPY_OUT_OF_SERVICE, "out of service");
        check(alarm == ALARM_AIR_IN_LINE && alarm_count == 9, "the last alarm");
        program_pump(1, 1);
        check(status == PUMP_NOT_ALLOWED, "no programming out of service");

        if (failures == 0) $display("pump: all checks pass");
        else $display("pump: %0d checks fail", failures);
        $finish(failures != 0);
    end
endmodule
