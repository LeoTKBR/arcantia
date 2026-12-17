// Class FluidSim.FluidSimActor
// Size: 0x258 (Inherited: 0x248)
struct AFluidSimActor : AActor {
	struct UFluidSimComponent* FluidSimComponent; // 0x248(0x08)
	struct UFluidSimEmitterComponent* FluidSimEmitter; // 0x250(0x08)
};

// Class FluidSim.FluidSimBlueprintLibrary
// Size: 0x28 (Inherited: 0x28)
struct UFluidSimBlueprintLibrary : UBlueprintFunctionLibrary {
};

// Class FluidSim.FluidSimComponent
// Size: 0x2c0 (Inherited: 0x220)
struct UFluidSimComponent : USceneComponent {
	struct FFluidSimParams FluidSimParams; // 0x218(0x88)
	struct UTexture2D* ColorMap; // 0x2a0(0x08)
	char pad_2A8[0x18]; // 0x2a8(0x18)

	void SetVorticityTrails(float VorticityTrailsIn); // Function FluidSim.FluidSimComponent.SetVorticityTrails // (Final|Native|Public|BlueprintCallable) // @ game+0x1403a90
	void SetVorticity(float VorticityIn); // Function FluidSim.FluidSimComponent.SetVorticity // (Final|Native|Public|BlueprintCallable) // @ game+0x1403a10
	void SetVolumeScale(struct FVector VolumeScaleIn); // Function FluidSim.FluidSimComponent.SetVolumeScale // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1403980
	void SetVolumeMotion(bool VolumeMotionIn); // Function FluidSim.FluidSimComponent.SetVolumeMotion // (Final|Native|Public|BlueprintCallable) // @ game+0x14038f0
	void SetVelocityDissipation(float VelocityDissipationIn); // Function FluidSim.FluidSimComponent.SetVelocityDissipation // (Final|Native|Public|BlueprintCallable) // @ game+0x1403870
	void SetTimeStep(float TimeStepIn); // Function FluidSim.FluidSimComponent.SetTimeStep // (Final|Native|Public|BlueprintCallable) // @ game+0x14037f0
	void SetSourceDissipation(float SourceDissipationIn); // Function FluidSim.FluidSimComponent.SetSourceDissipation // (Final|Native|Public|BlueprintCallable) // @ game+0x1403770
	void SetMotionVectorStrength(float MotionVectorStrengthIn); // Function FluidSim.FluidSimComponent.SetMotionVectorStrength // (Final|Native|Public|BlueprintCallable) // @ game+0x14035f0
	void SetFadeEdges(bool FadeEdgesIn); // Function FluidSim.FluidSimComponent.SetFadeEdges // (Final|Native|Public|BlueprintCallable) // @ game+0x1403560
	void SetEnabled(bool EnabledIn); // Function FluidSim.FluidSimComponent.SetEnabled // (Final|Native|Public|BlueprintCallable) // @ game+0x14034d0
	void SetDrawDebugBounds(bool DrawDebugBoundsIn); // Function FluidSim.FluidSimComponent.SetDrawDebugBounds // (Final|Native|Public|BlueprintCallable) // @ game+0x1403200
	void SetDensity(float DensityIn); // Function FluidSim.FluidSimComponent.SetDensity // (Final|Native|Public|BlueprintCallable) // @ game+0x1403180
	void SetComputeDimensions(struct FVector ComputeDimensionsIn); // Function FluidSim.FluidSimComponent.SetComputeDimensions // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x14030f0
	void SetColorIntensity(float ColorIntensityIn); // Function FluidSim.FluidSimComponent.SetColorIntensity // (Final|Native|Public|BlueprintCallable) // @ game+0x1403070
	void SetColorCurveScale(float ColorCurveScaleIn); // Function FluidSim.FluidSimComponent.SetColorCurveScale // (Final|Native|Public|BlueprintCallable) // @ game+0x1402ff0
	void SetColorCurve(struct UCurveLinearColor* ColorCurveIn); // Function FluidSim.FluidSimComponent.SetColorCurve // (Final|Native|Public|BlueprintCallable) // @ game+0x1402f60
	void SetBuoyancyGravity(struct FVector BuoyancyGravityIn); // Function FluidSim.FluidSimComponent.SetBuoyancyGravity // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1402ed0
	float GetVorticityTrails(); // Function FluidSim.FluidSimComponent.GetVorticityTrails // (Final|Native|Public|BlueprintCallable) // @ game+0x1402eb0
	float GetVorticity(); // Function FluidSim.FluidSimComponent.GetVorticity // (Final|Native|Public|BlueprintCallable) // @ game+0x1402e90
	struct FVector GetVolumeScale(); // Function FluidSim.FluidSimComponent.GetVolumeScale // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1402e60
	bool GetVolumeMotion(); // Function FluidSim.FluidSimComponent.GetVolumeMotion // (Final|Native|Public|BlueprintCallable) // @ game+0x1402e40
	float GetVelocityDissipation(); // Function FluidSim.FluidSimComponent.GetVelocityDissipation // (Final|Native|Public|BlueprintCallable) // @ game+0x1402e20
	float GetTimeStep(); // Function FluidSim.FluidSimComponent.GetTimeStep // (Final|Native|Public|BlueprintCallable) // @ game+0x1402e00
	float GetMotionVectorStrength(); // Function FluidSim.FluidSimComponent.GetMotionVectorStrength // (Final|Native|Public|BlueprintCallable) // @ game+0x1402da0
	bool GetFadeEdges(); // Function FluidSim.FluidSimComponent.GetFadeEdges // (Final|Native|Public|BlueprintCallable) // @ game+0x1402d80
	bool GetEnabled(); // Function FluidSim.FluidSimComponent.GetEnabled // (Final|Native|Public|BlueprintCallable) // @ game+0x1402d60
	bool GetDrawDebugBounds(); // Function FluidSim.FluidSimComponent.GetDrawDebugBounds // (Final|Native|Public|BlueprintCallable) // @ game+0x1402cd0
	float GetDensity(); // Function FluidSim.FluidSimComponent.GetDensity // (Final|Native|Public|BlueprintCallable) // @ game+0x1402cb0
	struct FVector GetComputeDimensions(); // Function FluidSim.FluidSimComponent.GetComputeDimensions // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1402c80
	float GetColorIntensity(); // Function FluidSim.FluidSimComponent.GetColorIntensity // (Final|Native|Public|BlueprintCallable) // @ game+0x1402c60
	float GetColorCurveScale(); // Function FluidSim.FluidSimComponent.GetColorCurveScale // (Final|Native|Public|BlueprintCallable) // @ game+0x1402c40
	struct UCurveLinearColor* GetColorCurve(); // Function FluidSim.FluidSimComponent.GetColorCurve // (Final|Native|Public|BlueprintCallable) // @ game+0x1402c20
	struct FVector GetBuoyancyGravity(); // Function FluidSim.FluidSimComponent.GetBuoyancyGravity // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1402bf0
};

// Class FluidSim.FluidSimEmitterComponent
// Size: 0x560 (Inherited: 0x520)
struct UFluidSimEmitterComponent : UStaticMeshComponent {
	struct FFluidSimEmitterParams EmitterParams; // 0x520(0x40)

	void SetMotionVectorStrength(float MotionVectorStrengthIn); // Function FluidSim.FluidSimEmitterComponent.SetMotionVectorStrength // (Final|Native|Public|BlueprintCallable) // @ game+0x1403670
	void SetEmitterPos(struct FVector4& EmitterPosIn); // Function FluidSim.FluidSimEmitterComponent.SetEmitterPos // (Final|Native|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x1403430
	void SetEmitterMultiplier(float EmitterMultiplierIn); // Function FluidSim.FluidSimEmitterComponent.SetEmitterMultiplier // (Final|Native|Public|BlueprintCallable) // @ game+0x14033b0
	void SetEmitterDir(struct FVector4& EmitterDirIn); // Function FluidSim.FluidSimEmitterComponent.SetEmitterDir // (Final|Native|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x1403310
	void SetEmitterBias(float EmitterBiasIn); // Function FluidSim.FluidSimEmitterComponent.SetEmitterBias // (Final|Native|Public|BlueprintCallable) // @ game+0x1403290
	float GetMotionVectorStrength(); // Function FluidSim.FluidSimEmitterComponent.GetMotionVectorStrength // (Final|Native|Public|BlueprintCallable) // @ game+0x1402dc0
	float GetEmitterMultiplier(); // Function FluidSim.FluidSimEmitterComponent.GetEmitterMultiplier // (Final|Native|Public|BlueprintCallable) // @ game+0x1402d40
	struct FVector4 GetEmitterDir(); // Function FluidSim.FluidSimEmitterComponent.GetEmitterDir // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1402d10
	float GetEmitterBias(); // Function FluidSim.FluidSimEmitterComponent.GetEmitterBias // (Final|Native|Public|BlueprintCallable) // @ game+0x1402cf0
};

// Class FluidSim.FluidSimRadialForceComponent
// Size: 0x4b0 (Inherited: 0x4a0)
struct UFluidSimRadialForceComponent : USphereComponent {
	float Force; // 0x4a0(0x04)
	char pad_4A4[0xc]; // 0x4a4(0x0c)

	void SetRadialForce(float ForceIn); // Function FluidSim.FluidSimRadialForceComponent.SetRadialForce // (Final|Native|Public|BlueprintCallable) // @ game+0x14036f0
	float GetRadialForce(); // Function FluidSim.FluidSimRadialForceComponent.GetRadialForce // (Final|Native|Public|BlueprintCallable) // @ game+0x1402de0
};

// Class FluidSim.VectorFieldFluidSim
// Size: 0x60 (Inherited: 0x48)
struct UVectorFieldFluidSim : UVectorField {
	int32_t SizeX; // 0x48(0x04)
	int32_t SizeY; // 0x4c(0x04)
	int32_t SizeZ; // 0x50(0x04)
	char pad_54[0xc]; // 0x54(0x0c)
};

// Class FluidSim.VectorFieldFluidSimComponent
// Size: 0x500 (Inherited: 0x4b0)
struct UVectorFieldFluidSimComponent : UVectorFieldComponent {
	char pad_4B0[0x40]; // 0x4b0(0x40)
	struct UVectorFieldFluidSim* FluidSimVectorField; // 0x4f0(0x08)
	char pad_4F8[0x8]; // 0x4f8(0x08)
};

