#include <WaveWorks.h>

using namespace WaveWorks;

static_assert(WAVEWORKS_VERSION_MAJOR == 2 && WAVEWORKS_VERSION_MINOR == 2 &&
              WAVEWORKS_VERSION_BUILD == 0, "review the Rust ABI for this SDK");
static_assert(sizeof(WindWavesSimulationSettings) == 136 &&
              sizeof(LocalWavesSimulationSettings) == 64 &&
              sizeof(LocalWavesDisturbance) == 16, "unexpected WaveWorks settings layout");
static_assert(uint32_t(ResourceType::MAX_NUM) == 15, "review ResourceType");

namespace {
struct Output {
    uint32_t width, height, slices, mipLevels;
};

struct Layout {
    uint32_t permanentCount, transientCount, constants, wrapSampler, clampSampler;
    Output wind, local;
    PrecalculatedGaussData gauss;
};

struct Allocation {
    uint32_t bytes, width, height, channels;
};

struct Binding {
    ResourceType type;
    uint32_t binding;
    uint16_t indexInPool, baseArraySlice, numArraySlices, baseMipLevel, numMipLevels;
    bool writable;
};

struct Dispatch {
    const char* shaderFileName;
    const void* code;
    const uint8_t* constants;
    uint32_t codeSize, constantSize, groups[3], count;
    // The largest 2.2 dispatch copies four inputs per cascade to three arrays.
    Binding resources[19];
};
}

extern "C" Result ww_create(SimulationLibrary** library, const WindWavesSimulationSettings* wind,
                            const LocalWavesSimulationSettings* local, Layout* layout) {
    SimulationDesc simulations[2];
    LibraryCreationDesc creation = {};
    creation.requestedSimulations = simulations;
    if (wind)
        simulations[creation.requestedSimulationsNum++] = {
            SimulationType::WIND_WAVES, uint32_t(wind->simulationQuality), SimulationBackend::GPU};
    if (local)
        simulations[creation.requestedSimulationsNum++] = {
            SimulationType::LOCAL_WAVES, uint32_t(local->simulationQuality), SimulationBackend::GPU};
    creation.enableValidation = true;
    Result status = CreateSimulationLibrary(creation, *library);
    if (status != Result::SUCCESS)
        return status;

    for (uint32_t i = 0; i < creation.requestedSimulationsNum; ++i) {
        const auto& sim = simulations[i];
        const bool isWind = sim.type == SimulationType::WIND_WAVES;
        status = SetSimulationSettings(**library, sim.type, isWind ? static_cast<const void*>(wind) : local);
        if (status != Result::SUCCESS) {
            DestroySimulationLibrary(**library);
            return status;
        }
        const auto& output = GetOutputDetails(**library, sim);
        (isWind ? layout->wind : layout->local) = {
            output.width, output.height, output.numArraySlices, output.numMipLevels};
    }

    const auto& desc = GetImplementationDesc(**library);
    const auto& offsets = GetLibraryDesc().spirvBindingOffsets;
    layout->permanentCount = desc.permanentPoolSize;
    layout->transientCount = desc.transientPoolSize;
    layout->constants = offsets.constantBufferOffset + desc.constantBufferDesc.registerIndex;
    for (uint32_t i = 0; i < desc.staticSamplerNum; ++i) {
        const auto& sampler = desc.staticSamplers[i];
        auto& binding = sampler.sampler == Sampler::LINEAR_WRAP ? layout->wrapSampler : layout->clampSampler;
        binding = offsets.samplerOffset + sampler.registerIndex;
    }
    if (!wind)
        return Result::SUCCESS;
    status = GetGaussData(**library, SimulationType::WIND_WAVES, layout->gauss);
    if (status != Result::SUCCESS)
        DestroySimulationLibrary(**library);
    return status;
}

extern "C" void ww_destroy(SimulationLibrary* library) {
    DestroySimulationLibrary(*library);
}

extern "C" Allocation ww_pool(const SimulationLibrary* library, bool permanent, uint32_t index) {
    const auto& desc = GetImplementationDesc(*library);
    const auto& r = permanent ? desc.permanentPool[index] : desc.transientPool[index];
    return {r.byteSize, r.width, r.height,
            r.format == Format::RGBA16_SFLOAT ? 4u : r.format == Format::R16_SFLOAT ? 1u : 0u};
}

extern "C" Result ww_set_wind(SimulationLibrary* library, const WindWavesSimulationSettings* settings) {
    return SetSimulationSettings(*library, SimulationType::WIND_WAVES, settings);
}

extern "C" Result ww_set_local(SimulationLibrary* library, const LocalWavesSimulationSettings* settings) {
    return SetSimulationSettings(*library, SimulationType::LOCAL_WAVES, settings);
}

extern "C" Result ww_reset_local(SimulationLibrary* library) {
    return ResetSimulation(*library, SimulationType::LOCAL_WAVES);
}

extern "C" Result ww_add_disturbances(SimulationLibrary* library,
                                      const LocalWavesDisturbance* disturbances, uint32_t count) {
    return AddLocalWavesDisturbances(*library, disturbances, count);
}

extern "C" Result ww_dispatches(SimulationLibrary* library, const DispatchDesc** dispatches,
                                uint32_t* dispatchCount) {
    return GetSimulationDispatches(*library, *dispatches, *dispatchCount);
}

extern "C" Result ww_dispatch(const SimulationLibrary* library, const DispatchDesc* dispatches,
                              uint32_t index, Dispatch* out) {
    const auto& desc = GetImplementationDesc(*library);
    const auto& pass = dispatches[index];
    const auto& pipeline = desc.pipelines[pass.pipelineIndex];
    if (pass.resourceNum > sizeof(out->resources) / sizeof(Binding) || !pipeline.computeShaderSPIRV.bytecode)
        return Result::FAILURE;
    *out = {};
    out->shaderFileName = pipeline.shaderFileName;
    out->code = pipeline.computeShaderSPIRV.bytecode;
    out->codeSize = uint32_t(pipeline.computeShaderSPIRV.size);
    out->constants = pass.constantBufferData;
    out->constantSize = pass.constantBufferDataSize;
    out->groups[0] = pass.numGroupsX;
    out->groups[1] = pass.numGroupsY;
    out->groups[2] = pass.numGroupsZ;
    out->count = pass.resourceNum;

    const auto& offsets = GetLibraryDesc().spirvBindingOffsets;
    uint32_t next = 0;
    for (uint32_t i = 0; i < pipeline.descriptorRangeNum; ++i) {
        const auto& range = pipeline.descriptorRanges[i];
        const bool write = range.descriptorType == DescriptorType::STORAGE_TEXTURE ||
                           range.descriptorType == DescriptorType::STORAGE_STRUCTURED_BUFFER;
        const auto offset = write ? offsets.storageTextureAndBufferOffset : offsets.textureOffset;
        for (uint32_t j = 0; j < range.descriptorNum; ++j, ++next) {
            if (next >= pass.resourceNum)
                return Result::FAILURE;
            const auto& r = pass.resources[next];
            if (r.type >= ResourceType::MAX_NUM)
                return Result::FAILURE;
            out->resources[next] = {r.type, offset + range.baseRegisterIndex + j, r.indexInPool,
                                    r.baseArraySlice, r.numArraySlices, r.baseMipLevel, r.numMipLevels, write};
        }
    }
    return next == pass.resourceNum ? Result::SUCCESS : Result::FAILURE;
}
