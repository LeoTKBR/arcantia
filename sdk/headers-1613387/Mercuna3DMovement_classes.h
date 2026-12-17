// Class Mercuna3DMovement.Mercuna3DMovementComponent
// Size: 0x210 (Inherited: 0x158)
struct UMercuna3DMovementComponent : UPawnMovementComponent {
	char pad_158[0x20]; // 0x158(0x20)
	struct FMercuna3DMovementProperties MovementProperties; // 0x178(0x3c)
	char bPositionCorrected : 1; // 0x1b4(0x01)
	char pad_1B4_1 : 7; // 0x1b4(0x01)
	char pad_1B5[0x3]; // 0x1b5(0x03)
	struct FVector PendingImpulseToApply; // 0x1b8(0x0c)
	struct FVector Acceleration; // 0x1c4(0x0c)
	struct FVector AngularVelocity; // 0x1d0(0x0c)
	char pad_1DC[0x24]; // 0x1dc(0x24)
	float MaxSimulationTimeStep; // 0x200(0x04)
	int32_t MaxSimulationIterations; // 0x204(0x04)
	char pad_208[0x8]; // 0x208(0x08)

	void SetVelocity(struct FVector NewVelocity); // Function Mercuna3DMovement.Mercuna3DMovementComponent.SetVelocity // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1b73410
	void SetAngularVelocity(struct FVector NewAngVel); // Function Mercuna3DMovement.Mercuna3DMovementComponent.SetAngularVelocity // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1b73380
	struct FVector GetLocalVelocity(); // Function Mercuna3DMovement.Mercuna3DMovementComponent.GetLocalVelocity // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure|Const) // @ game+0x1b73340
	struct FRotator GetLocalRotationRate(); // Function Mercuna3DMovement.Mercuna3DMovementComponent.GetLocalRotationRate // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure|Const) // @ game+0x1b732f0
	void AddImpulse(struct FVector Impulse); // Function Mercuna3DMovement.Mercuna3DMovementComponent.AddImpulse // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1b73260
};

// Class Mercuna3DMovement.Mercuna3DMovementInterface
// Size: 0x28 (Inherited: 0x28)
struct UMercuna3DMovementInterface : UInterface {
};

