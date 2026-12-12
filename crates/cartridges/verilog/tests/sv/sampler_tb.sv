// Behaviour of the generated sampler module (model/domain/sampler.tuml),
// whose list of at most 8 readings is unrolled into 8 registers and a count
// (model/targets/systemverilog.tuml). Hand-written: it checks the generated
// RTL against the model, not against itself.
// Run by scripts/check-hardware.sh with Verilator (--binary --assert).
module sampler_tb;
    import sampler_pkg::*;

    logic clk = 1'b0;
    logic rst = 1'b1;
    sampler_event_t ev = SAMPLER_EV_NONE;
    logic signed [31:0] sample_value = 0;
    logic signed [31:0] high_readings_floor = 0;
    logic [3:0] readings_count;
    logic [9:0] readings_0, readings_1, readings_2, readings_3;
    logic [9:0] readings_4, readings_5, readings_6, readings_7;
    logic [9:0] limit;
    level_t level;
    logic [12:0] total;
    logic [9:0] peak;
    sampler_sampling_t sampling;
    logic [7:0] high_readings;
    logic high_readings_out_of_range;
    sampler_status_t status;
    int failures = 0;

    sampler dut (.*);

    always #5 clk = ~clk;

    // One event in one clock cycle; the status is valid after it.
    task automatic step(input sampler_event_t e);
        ev = e;
        @(posedge clk);
        #1;
        ev = SAMPLER_EV_NONE;
    endtask

    task automatic check(input logic ok, input string what);
        if (!ok) begin
            $display("FAIL: %s (state %s, status %s, count %0d, total %0d)", what,
                     sampling.name(), status.name(), readings_count, total);
            failures++;
        end
    endtask

    task automatic sample(input int value);
        sample_value = value;
        step(SAMPLER_EV_SAMPLE);
    endtask

    initial begin
        // Reset: an empty window.
        @(posedge clk);
        #1;
        rst = 1'b0;
        check(sampling == SAMPLER_SAMPLING_COLLECTING, "reset to Collecting");
        check(readings_count == 0 && total == 0 && peak == 0, "an empty window");
        check(limit == 800 && level == LEVEL_NORMAL, "reset values");
        check(high_readings == 8'b0, "an empty window selects nothing");

        // Out of range, and not allowed.
        sample(1001);
        check(status == SAMPLER_OUT_OF_RANGE && readings_count == 0, "value 1001");
        sample(-1);
        check(status == SAMPLER_OUT_OF_RANGE, "a negative value");
        step(SAMPLER_EV_CHECK);
        check(status == SAMPLER_NOT_ALLOWED, "no check while collecting");

        // Seven samples keep collecting; the total is their sum.
        sample(100);
        check(status == SAMPLER_OK && readings_count == 1 && readings_0 == 100, "first sample");
        sample(900);
        sample(250);
        sample(0);
        sample(1000);
        sample(400);
        sample(600);
        check(sampling == SAMPLER_SAMPLING_COLLECTING && readings_count == 7, "seven samples");
        check(readings_4 == 1000 && readings_6 == 600, "in the order added");
        check(total == 3250, "the total is the sum");

        // The query sees only the positions the window holds.
        high_readings_floor = 500;
        #1;
        check(!high_readings_out_of_range, "the floor is in range");
        check(high_readings == 8'b0101_0010, "readings above 500: positions 1, 4 and 6");
        high_readings_floor = 1001;
        #1;
        check(high_readings_out_of_range && high_readings == 8'b0, "floor 1001");
        high_readings_floor = 0;
        #1;
        check(high_readings == 8'b0111_0111, "above 0: every held reading but the 0");

        // The eighth fills the window.
        sample(300);
        check(sampling == SAMPLER_SAMPLING_FULL && readings_count == 8, "full");
        check(readings_7 == 300 && total == 3550, "the eighth reading");
        check(high_readings == 8'b1111_0111, "the eighth position is selected now");
        sample(10);
        check(status == SAMPLER_NOT_ALLOWED && readings_count == 8, "no ninth sample");

        // 900 and 1000 are above the limit of 800.
        step(SAMPLER_EV_CHECK);
        check(sampling == SAMPLER_SAMPLING_ALARMED && level == LEVEL_ALARM, "alarm");
        check(peak == 1000, "the peak is the largest reading, at position 4");
        step(SAMPLER_EV_RESET);
        check(sampling == SAMPLER_SAMPLING_COLLECTING && level == LEVEL_NORMAL, "reset");
        check(peak == 0, "reset clears the peak");
        check(readings_count == 0 && total == 0 && high_readings == 8'b0, "the window is empty");

        // A window with no reading above the limit stays full.
        repeat (8) sample(800);
        check(sampling == SAMPLER_SAMPLING_FULL && total == 6400, "eight readings of 800");
        step(SAMPLER_EV_CHECK);
        check(status == SAMPLER_OK && sampling == SAMPLER_SAMPLING_FULL, "no alarm at the limit");
        check(level == LEVEL_NORMAL, "the level stays normal");
        check(peak == 800, "equal readings: the peak is their value");
        step(SAMPLER_EV_RESET);
        sample(5);
        check(readings_count == 1 && readings_0 == 5 && total == 5, "a new window");

        if (failures == 0) $display("sampler: all checks pass");
        else $display("sampler: %0d checks fail", failures);
        $finish(failures != 0);
    end
endmodule
